// call.rs:13
fn call_expr(c: Ctx, s: Low, e: Expr, name: String, args: List<Arg>) -> MadeVal
  match sig_of(c, name)
    Sig x => return call_fn(c, s, x, args)
    NoSig => _ = e
  match fields(c, name)
    Fields f =>
      if call_expr_exact(f.list, args)
        return record(c, s, name, f.list, args)
    NoFields => _ = e
  if names.record_fields(c.env, name) is not NoKey
    return call_expr_made(c, s, 0, name, args)
  if names.variant_fields(c.env, name) is not NoKey
    return call_expr_made(c, s, 1, name, args)
  match names.builtin_fn(name)
    names.BuiltinFn b => return builtin(c, s, e, name, b.arity, args.map(a => a.value))
    NoKey => return MadeVal(state: cannot(s, "wywołanie " + name), value: unit_val())

// Czy każde pole jest podane dokładnie raz.
fn call_expr_exact(fs: List<Field>, args: List<Arg>) -> Bool
  if len(args) != len(fs)
    return false
  for f in fs
    if len(args.filter(a => call_expr_name(a.name) == f.name)) != 1
      return false
  return true

// Rekord albo wariant, który tworzy i sprawdza runtime.
fn call_expr_made(c: Ctx, s: Low, variant: Int, name: String, args: List<Arg>) -> MadeVal
  m = in_order(c, s, args.map(a => a.value))
  vs = m.value
  d = desc_text(m.state, add_words(new_desc(), [variant]), name)
  words = add_words(d.value, [len(args)])
  t = desc_texts(d.state, words, args.map(a => call_expr_name(a.name)))
  whole = t.value
  p = put_desc(t.state, whole)
  number = p.value
  return described(c, p.state, "v_mk", number, vs)

fn call_expr_name(n: MaybeName) -> String
  match n
    Named x => return x.name
    NoName => return ""

// call.rs:44
fn call_fn(c: Ctx, s: Low, x: Sig, args: List<Arg>) -> MadeVal
  n = len(x.params)
  to = call_fn_places(x.decl, args)
  // Argument, którego funkcja nie zna, nie jest liczony.
  var items = []
  var places = []
  var by_arg = empty_map() as Map<Int, Int>
  var i = 0
  for a in args
    if at(to, i) >= 0
      by_arg = put(by_arg, i, len(items))
      items = items + [a.value]
      places = places + [at(to, i)]
    i = i + 1
  var order = []
  for k in moves.args_order(args.map(a => a.value))
    if has_key(by_arg, k)
      order = order + [get(by_arg, k) as Int or 0]
  m = sequence(c, s, items, order)
  vs = m.value
  var g = m.state
  var by_param = empty_map() as Map<Int, Int>
  i = 0
  for p in places
    old = get(by_param, p) as Int or -1
    if old >= 0
      g = done(g, at(vs, old))
    by_param = put(by_param, p, i)
    i = i + 1
  var got = []
  var fine = true
  i = 0
  while i < n
    k = get(by_param, i) as Int or -1
    if k >= 0
      v = at(vs, k)
      got = got + [v]
      fine = fine && call_fn_fits(g.kinds, v.kind, at(x.params, i))
    else
      got = got + [unit_val()]
      fine = false
    i = i + 1
  if fine
    return call_sig(c, want(c, g, x.decl.name, false), x.id, x.ret, x.params, x.lent, got)
  // Rodzaj znany dopiero w trakcie: wersja, która sprawdza typy wszystkich argumentów.
  return call_sig(c, want(c, g, x.decl.name, true), x.any, x.ret, x.params.map(_p => KDyn as Kind), x.lent.map(_l => false), got)

// Numer parametru dla każdego argumentu albo −1.
fn call_fn_places(d: FnDecl, args: List<Arg>) -> List<Int>
  var out = []
  var next = 0
  for a in args
    match a.name
      Named n =>
        var place = -1
        var i = 0
        for p in d.params
          if place < 0 && p.name == n.name
            place = i
          i = i + 1
        out = out + [place]
      NoName =>
        if next < len(d.params)
          out = out + [next]
        else
          out = out + [-1]
        next = next + 1
  return out

fn call_fn_fits(u: Kinds, from: Kind, to: Kind) -> Bool
  return to is KDyn || from is KNever || fits(u, from, to) || from is KInt && to is KFloat

// call.rs:84
fn record(c: Ctx, s: Low, name: String, fs: List<Field>, args: List<Arg>) -> MadeVal
  k = KRec(name: name)
  l = rec_layout(c, s, k)
  shape = l.value
  m = in_order(c, l.state, args.map(a => a.value))
  got = m.value
  var g = m.state
  var vs = []
  for f in fs
    i = len(vs)
    w = wh_field(g, name, f.name)
    where = w.value
    t = placed(f.shape, "f" + name + "." + to_string(i))
    x = checked(c, w.state, record_arg(got, args, f.name), t, where, at(shape.fields, i).kind)
    v = x.value
    g = x.state
    vs = vs + [v]
  p = rep(c, g, k)
  number = p.value
  g = call_r(c, p.state, "alloc", [Imm(value: shape.size)])
  r = last_reg(g)
  g = ins(g, Store(size: SizeX, value: Imm(value: number), at: RegAt(reg: r, offset: 8)))
  var n = 0
  for v in vs
    f = at(shape.fields, n)
    o = own(c, g, v)
    from = o.value
    g = store(o.state, from, f.kind, RegAt(reg: r, offset: f.offset))
    n = n + 1
  return owned(c, g, k, AtOperand(value: InReg(reg: r)))

fn record_arg(got: List<Val>, args: List<Arg>, name: String) -> Val
  var i = 0
  for a in args
    if call_expr_name(a.name) == name
      return at(got, i)
    i = i + 1
  return never_val()

// call.rs:111
fn el_kind(u: Kinds, k: Kind) -> Kind
  if list_kind(u, k) is KDyn
    return KDyn
  return k

// call.rs:115
fn listed(c: Ctx, s: Low, v: Val) -> MadeVal
  if is_list(v.kind)
    return MadeVal(state: s, value: v)
  d = to_dyn(c, s, v)
  x = d.value
  o = own(c, d.state, x)
  from = o.value
  w = mem_at(o.state, from, KDyn)
  m = w.value
  a = addr_of(w.state, m)
  g = try_call(c, addr(w.state, m), "v_iter", [a])
  return owned(c, g, KList(item: KDyn), AtOperand(value: InReg(reg: last_reg(g))))

// Lista, po której chodzi lambda. Zostaje w zmiennej, gdy lambda też ją czyta.
// call.rs:127
fn source(c: Ctx, s: Low, xs: Expr, inner: moves.Names) -> MadeVal
  match xs.kind
    Ident n =>
      i = find(s, n.name)
      if i >= 0 && has_key(inner, n.name)
        return MadeVal(state: s, value: read_var(s, i))
    _ => _ = xs
  return ex(c, s, xs)

// call.rs:137
fn map_filter(c: Ctx, s: Low, e: Expr, object: Expr, name: String, f: Expr) -> MadeVal
  match f.kind
    Lambda l =>
      inner = drop_key(moves.expr_names(f), l.param)
      m = source(c, mark_lambda(s, l.param, l.body), object, inner)
      o = m.value
      if is_list(o.kind)
        r = map_filter_list(c, m.state, o, name, f)
        v = r.value
        return MadeVal(state: done(r.state, o), value: v)
      return map_filter_dyn(c, m.state, e, o, name, f)
    _ => return MadeVal(state: bug(s, "to nie lambda"), value: never_val())

fn map_filter_list(c: Ctx, s: Low, l: Val, name: String, f: Expr) -> MadeVal
  if name == "map"
    return mapped(c, s, l, f)
  return filtered(c, s, l, f)

// Lista w środku wartości dynamicznej.
fn map_filter_dyn(c: Ctx, s: Low, e: Expr, o: Val, name: String, f: Expr) -> MadeVal
  x = seen(c, s, o)
  all = x.value
  p = mem(x.state, all)
  m = p.value
  tag = next_reg(p.state)
  var g = int_ins(p.state, Load(size: SizeB, d: tag, at: m))
  yes = next_label(g)
  no = yes + 1
  g = start(br(labels(g, 2), CcEq, tag, Imm(value: 9), yes, no), no)
  side = aside_of(g)
  r = invoke(c, g, e, name, [(all with tok: 0), unit_val()], [NoName], [])
  v = r.value
  g = call_r(c, done(r.state, v), "v_orblock", [])
  g = start(aside_end(fail(g, last_reg(g)), side), yes)
  w = load(g, past(m, 8), list_kind(g.kinds, KDyn))
  l = w.value
  t = map_filter_list(c, w.state, l, name, f)
  out = t.value
  return MadeVal(state: done(t.state, all), value: out)

// call.rs:170 (each)
fn each_begin(s: Low, l: Val) -> MadeLoop
  o = opnd(l)
  r = reg_of(s, o)
  var g = list_len(reg(s, o), r)
  n = last_reg(g)
  g = items_at(g, r)
  p = last_reg(g)
  i = next_reg(g)
  g = int_ins(g, LoadInt(d: i, value: 0))
  top = next_label(g)
  body = top + 1
  end = top + 2
  g = start(deeper(jmp(labels(g, 3), top), 1), top)
  g = start(br(g, CcLt, i, InReg(reg: n), body, end), body)
  temps = temp_count(g)
  m = elem_at(g, p, i, item_kind(l.kind))
  item = m.value
  return MadeLoop(state: m.state, value: Loop(top: top, end: end, n: n, i: i, p: p, item: item, temps: temps))

fn each_end(s: Low, l: Loop) -> Low
  g = ins(end_temps(s, l.temps), IntOp(op: AluAdd, d: l.i, left: l.i, right: Imm(value: 1)))
  return start(deeper(jmp(g, l.top), -1), l.end)

// Zakres zmiennych z elementem listy pod nazwą parametru lambdy. Kończy go `close_scope`. Element, którego
// lambda nie zabiera, jest tylko czytany.
// call.rs:193 (applied)
fn applied_begin(c: Ctx, s: Low, f: Expr, k: Kind, m: Memory, only: Int) -> Low
  match f.kind
    Lambda l =>
      g = open_scope(s)
      match l.body
        ExprBody x =>
          return element(c, g, l.param, note_key(f.id, 0), k, m, only, false, moves.taken_in(x.value, l.param, s.moved))
        BlockBody b =>
          set = has_key(moves.assigned(b.steps), l.param)
          return element(c, g, l.param, note_key(f.id, 0), k, m, only, set, moves.taken_any(b.steps, l.param, s.moved))
    _ => return bug(s, "to nie lambda")

// call.rs:209
fn taken_from(c: Ctx, s: Low, m: Memory, x: Val, only: Int) -> MadeAt
  if only < 0
    return own(c, s, x)
  k = x.kind
  var g = s
  var a = x.at
  match x.at
    AtMemory from =>
      g = temp(g, k)
      to = last_place(g)
      g = copy(g, to, from.at, size_of(k))
      a = AtMemory(at: to)
    _ => _ = k
  one = next_label(g)
  many = one + 1
  end = one + 2
  g = start(br(labels(g, 3), CcNe, only, Imm(value: 0), one, many), one)
  g = start(jmp(zero(g, AtMemory(at: m), k), end), many)
  g = start(jmp(inc(c, g, a, k), end), end)
  return MadeAt(state: g, value: a)

// call.rs:232
fn sole(s: Low, l: Val) -> MadeInt
  if l.tok == 0 || is_scalar(item_kind(l.kind))
    return MadeInt(state: s, value: -1)
  o = opnd(l)
  r = reg_of(s, o)
  var g = reg(s, o)
  n = next_reg(g)
  g = int_ins(g, Load(size: SizeX, d: n, at: RegAt(reg: r, offset: 0)))
  g = int_ins(g, SetIf(cc: CcEq, d: n + 1, left: n, right: Imm(value: 1)))
  return MadeInt(state: g, value: n + 1)

// call.rs:243
fn lambda_value(c: Ctx, s: Low, f: Expr) -> MadeVal
  match f.kind
    Lambda l =>
      match l.body
        ExprBody x => return ex(c, s, x.value)
        BlockBody b => return lambda_block(c, s, b.steps, note_key(f.id, 4))
    _ => return MadeVal(state: bug(s, "to nie lambda"), value: never_val())

fn lambda_block(c: Ctx, s: Low, steps: List<Stmt>, key: Int) -> MadeVal
  var g = s
  for id in moves.ref_lets(steps, g.moved)
    g = g with views: put(g.views, id, true)
  n = note(g, key, KNever)
  k = n.value
  f = fresh(n.state, k)
  to = f.value
  exit = next_label(f.state)
  g = labels(f.state, 1)
  outer = g.ret
  g = g with ret: (no_ret() with kind: k, at: to, exit: exit, keep: held_count(g), key: key)
  g = close_scope(fall_off(c, stmts(c, open_scope(g), steps)))
  return owned(c, start((g with ret: outer), exit), k, to)

// call.rs:264
fn mapped(c: Ctx, s: Low, l: Val, f: Expr) -> MadeVal
  key = note_key(f.id, 5)
  n = note(s, key, KNever)
  to = el_kind(n.state.kinds, n.value)
  e = el(c, n.state, to)
  number = e.value
  o = opnd(l)
  r = reg_of(e.state, o)
  var g = list_len(reg(e.state, o), r)
  size = last_reg(g)
  // Długość rośnie z każdym wynikiem, więc przy błędzie zwolnią się tylko zapisane.
  g = call_r(c, g, "l_room", [Imm(value: number), InReg(reg: size)])
  out = last_reg(g)
  w = owned(c, g, list_kind(g.kinds, to), AtOperand(value: InReg(reg: out)))
  v = w.value
  g = items_at(w.state, out)
  q = last_reg(g)
  m = sole(g, l)
  only = m.value
  h = each_begin(m.state, l)
  loop = h.value
  g = applied_begin(c, h.state, f, item_kind(l.kind), loop.item, only)
  x = lambda_value(c, g, f)
  y = x.value
  g = close_scope(map_item(c, x.state, y, to, key, q, loop.i, out))
  return MadeVal(state: each_end(g, loop), value: v)

fn map_item(c: Ctx, s: Low, v: Val, to: Kind, key: Int, q: Int, i: Int, out: Int) -> Low
  n = note(s, key, v.kind)
  if el_kind(n.state.kinds, n.value) != to
    return done(n.state, v)
  w = coerce(c, n.state, v, to)
  x = w.value
  o = own(c, w.state, x)
  from = o.value
  m = elem_at(o.state, q, i, to)
  place = m.value
  g = store(m.state, from, to, place)
  size = next_reg(g)
  h = int_ins(g, IntOp(op: AluAdd, d: size, left: i, right: Imm(value: 1)))
  return ins(h, Store(size: SizeX, value: InReg(reg: size), at: RegAt(reg: out, offset: 32)))

// call.rs:293
fn filtered(c: Ctx, s: Low, l: Val, f: Expr) -> MadeVal
  k = item_kind(l.kind)
  e = el(c, s, k)
  number = e.value
  var g = call_r(c, e.state, "l_room", [Imm(value: number), Imm(value: 0)])
  out = last_reg(g)
  w = owned(c, g, l.kind, AtOperand(value: InReg(reg: out)))
  v = w.value
  h = each_begin(w.state, l)
  loop = h.value
  yes = next_label(h.state)
  no = yes + 1
  g = labels(h.state, 2)
  keep = next_reg(g)
  g = filtered_test(c, applied_begin(c, new_int(g), f, k, loop.item, -1), f, keep)
  g = start(br(close_scope(g), CcNe, keep, Imm(value: 0), yes, no), yes)
  x = load(g, loop.item, k)
  item = x.value
  o = own(c, x.state, item)
  from = o.value
  p = push(c, o.state, out, from, k, number)
  r = p.value
  g = start(jmp(ins(p.state, Move(d: out, from: r)), no), no)
  return MadeVal(state: each_end(g, loop), value: v)

// Wynik lambdy, 0 albo 1, w rejestrze keep.
fn filtered_test(c: Ctx, s: Low, f: Expr, keep: Int) -> Low
  match f.kind
    Lambda l =>
      match l.body
        ExprBody x =>
          yes = next_label(s)
          no = yes + 1
          end = yes + 2
          g = start(cond(c, labels(s, 3), x.value, yes, no), yes)
          h = start(jmp(ins(g, LoadInt(d: keep, value: 1)), end), no)
          return start(jmp(ins(h, LoadInt(d: keep, value: 0)), end), end)
        BlockBody =>
          m = lambda_value(c, s, f)
          v = m.value
          b = boolean(c, m.state, v)
          o = b.value
          return put_at(b.state, AtOperand(value: o), KBool, AtOperand(value: InReg(reg: keep)))
    _ => return bug(s, "to nie lambda")

// call.rs:333
fn method(c: Ctx, s: Low, e: Expr, object: Expr, name: String, types: List<TypeExpr>, args: List<Arg>) -> MadeVal
  // threads.map(lista, lambda) liczy tu po kolei: wynik jest ten sam.
  if name == "map" && len(args) == 2
    return method(c, s, e, at(args, 0).value, name, types, [at(args, 1)])
  positional = len(types) == 0 && len(args.filter(a => a.name is Named)) == 0
  if positional && (name == "map" || name == "filter") && len(args) == 1
    f = at(args, 0).value
    if method_inlines(s, f)
      return map_filter(c, s, e, object, name, f)
  m = in_order(c, s, [object] + args.map(a => a.value))
  vs = m.value
  if positional && len(vs) == 2
    x = at(vs, 1)
    if name == "write" && x.kind is KText
      return method_write(c, m.state, e.line, at(vs, 0), x)
    if name == "choice" && is_list(x.kind)
      return method_choice(c, m.state, e.line, at(vs, 0), x)
  if positional && len(vs) == 3 && name == "int" && at(vs, 1).kind is KInt && at(vs, 2).kind is KInt
    return method_random(c, m.state, e.line, vs)
  if positional && len(vs) == 1 && name == "reverse" && is_list(at(vs, 0).kind)
    return method_reverse(c, m.state, at(vs, 0))
  k = method_kind(name, vs)
  v = invoke(c, m.state, e, name, vs, args.map(a => a.name), method_types(e.id, types))
  x = v.value
  return coerce(c, v.state, x, k)

fn method_types(id: Int, types: List<TypeExpr>) -> List<PlacedType>
  var out = []
  for t in types
    out = out + [placed(t, "e" + to_string(id) + ".t" + to_string(len(out)))]
  return out

// Zmienna z otoczenia przypisywana w lambdzie zmienia się tylko w kopii, więc taka lambda jest osobną funkcją.
fn method_inlines(s: Low, f: Expr) -> Bool
  match f.kind
    Lambda l =>
      match l.body
        ExprBody => return true
        BlockBody b =>
          for n in sorted_names(moves.assigned(b.steps))
            if n != l.param && find(s, n) >= 0
              return false
          return true
    _ => return false

fn method_write(c: Ctx, s: Low, line: Int, object: Val, x: Val) -> MadeVal
  m = seen(c, s, object)
  used = m.value
  a = m.address
  out = dyn_out(m.state)
  to = out.at
  o = out.address
  t = str_addr(out.state, x)
  p = t.value
  g = try_call(c, t.state, "write_", [o, a, p, Imm(value: line)])
  return owned(c, done(done(g, x), used), KDyn, AtMemory(at: to))

fn method_random(c: Ctx, s: Low, line: Int, vs: List<Val>) -> MadeVal
  m = seen(c, s, at(vs, 0))
  used = m.value
  p = m.address
  g = try_call(c, m.state, "random", [p, opnd(at(vs, 1)), opnd(at(vs, 2)), Imm(value: line)])
  r = last_reg(g)
  return MadeVal(state: done(g, used), value: int_val(r))

fn method_choice(c: Ctx, s: Low, line: Int, object: Val, l: Val) -> MadeVal
  m = seen(c, s, object)
  used = m.value
  p = m.address
  k = item_kind(l.kind)
  e = el(c, m.state, k)
  number = e.value
  o = opnd(l)
  r = reg_of(e.state, o)
  var g = temp(reg(e.state, o), k)
  to = last_place(g)
  a = addr_of(g, to)
  g = try_call(c, addr(g, to), "choice", [a, p, InReg(reg: r), Imm(value: number), Imm(value: line)])
  x = load(g, to, k)
  got = x.value
  w = owned(c, x.state, k, got.at)
  v = w.value
  return MadeVal(state: done(done(w.state, l), used), value: v)

fn method_reverse(c: Ctx, s: Low, l: Val) -> MadeVal
  e = el(c, s, item_kind(l.kind))
  number = e.value
  o = own(c, e.state, l)
  from = o.value
  g = call_r(c, o.state, "l_rev", [method_reverse_from(from), Imm(value: number)])
  return owned(c, g, l.kind, AtOperand(value: InReg(reg: last_reg(g))))

fn method_reverse_from(a: At) -> Operand
  match a
    AtOperand o => return o.value
    _ => return Imm(value: 0)

fn method_kind(name: String, vs: List<Val>) -> Kind
  if len(vs) == 1
    if name == "read" || name == "read_line"
      return KText
    if name == "read_bytes"
      return KBytes
    if contains(["args", "lines", "pressed", "held"], name)
      return KList(item: KText)
    if name == "chunks"
      return KList(item: KBytes)
    if name == "is_open"
      return KBool
  if len(vs) == 2 && name == "choice"
    return item_kind(at(vs, 1).kind)
  return KDyn

// call.rs:406
fn call_desc(c: Ctx, s: Low, line: Int, name: String, vs: List<Val>, arg_names: List<MaybeName>, types: List<PlacedType>) -> MadeCallDesc
  var g = s
  var plain = []
  var named = []
  var all = []
  var i = 0
  for v in vs
    n = call_desc_name(arg_names, i - 1)
    if n == ""
      all = all + [v]
    else
      plain = plain + [n]
      named = named + [v]
    i = i + 1
  t = desc_text(g, new_desc(), name)
  words = add_words(t.value, [line, len(all) - 1, len(plain), len(types)])
  m = desc_texts(t.state, words, plain)
  var d = m.value
  g = m.state
  for x in types
    o = ty(c, g, x)
    a = o.value
    g = o.state
    match a
      Imm n => d = add_words(d, [n.value])
      _ =>
        g = cannot(g, "linia " + to_string(line) + ": typ zależny od zmiennych w wywołaniu " + name)
        d = add_words(d, [0])
  p = put_desc(g, d)
  number = p.value
  return MadeCallDesc(state: p.state, at: number, vals: all + named)

fn call_desc_name(arg_names: List<MaybeName>, i: Int) -> String
  if i < 0 || i >= len(arg_names)
    return ""
  return call_expr_name(at(arg_names, i))

// call.rs:428
fn invoke(c: Ctx, s: Low, e: Expr, name: String, vs: List<Val>, arg_names: List<MaybeName>, types: List<PlacedType>) -> MadeVal
  m = call_desc(c, s, e.line, name, vs, arg_names, types)
  d = m.at
  all = m.vals
  return described(c, m.state, "v_call", d, all)

// call.rs:435
fn builtin(c: Ctx, s: Low, e: Expr, name: String, arity: Int, items: List<Expr>) -> MadeVal
  if len(items) == 1
    if name == "len"
      m = ex(c, s, at(items, 0))
      v = m.value
      return len_of(c, m.state, v)
    if contains(["to_float", "sqrt", "floor", "abs"], name)
      m = ex(c, s, at(items, 0))
      v = m.value
      return number_call(c, m.state, name, v)
  if len(items) != 2
    return builtin_rest(c, s, name, arity, items)
  x = at(items, 0)
  y = at(items, 1)
  if name == "at"
    m = pair(c, s, x, y)
    l = m.left
    i = m.right
    return at_call(c, m.state, l, i)
  if contains(["bit_and", "bit_or", "bit_xor", "shift_left", "shift_right"], name)
    m = pair(c, s, x, y)
    a = m.left
    b = m.right
    if a.kind is KInt && b.kind is KInt
      return bits_call(c, m.state, name, a, b)
    d = dyn_call(c, m.state, "b_" + name + "_", [a, b])
    v = d.value
    return coerce(c, d.state, v, KInt)
  if name == "get" && moves.takes_value(x, s.moved)
    m = take_value(c, s, x, y)
    match m.value
      Val v => return MadeVal(state: m.state, value: v)
      NoVal => return builtin_rest(c, m.state, name, arity, items)
  if name == "sort_by"
    match y.kind
      Lambda f => return sort_call(c, s, x, y, f.param, f.body)
      _ => _ = e
  if name == "join" && sig_of(c, "split") is NoSig
    match x.kind
      Call f =>
        if f.name == "split" && len(f.args) == 2
          return builtin_swap(c, s, [at(f.args, 0).value, at(f.args, 1).value, y])
      _ => _ = e
  return builtin_rest(c, s, name, arity, items)

// join(split(t, a), b) bez listy kawałków.
fn builtin_swap(c: Ctx, s: Low, items: List<Expr>) -> MadeVal
  m = sequence(c, s, items, [0, 1, 2])
  vs = m.value
  if len(vs.filter(v => v.kind is not KText)) == 0
    return str_out(c, m.state, "s_swap", vs)
  l = dyn_call(c, m.state, "b_split_", [at(vs, 0), at(vs, 1)])
  parts = l.value
  j = dyn_call(c, l.state, "b_join_", [parts, at(vs, 2)])
  v = j.value
  return coerce(c, j.state, v, KText)

// Argumenty są już policzone po kolei, a o reszcie decydują ich rodzaje.
fn builtin_rest(c: Ctx, s: Low, name: String, arity: Int, items: List<Expr>) -> MadeVal
  m = sequence(c, s, items, moves.call_order(name, items))
  vs = m.value
  if len(vs) == 1
    return builtin_one(c, m.state, name, arity, vs, at(vs, 0))
  if len(vs) == 2
    return builtin_two(c, m.state, name, arity, vs, at(vs, 0), at(vs, 1))
  if name == "replace_at" && at(vs, 1).kind is KInt
    k = at(vs, 0).kind
    if is_list(k) || (k is KBytes && at(vs, 2).kind is KInt)
      return replace_call(c, m.state, vs)
  return builtin_dyn(c, m.state, name, arity, vs)

fn builtin_one(c: Ctx, s: Low, name: String, arity: Int, vs: List<Val>, v: Val) -> MadeVal
  if v.kind is KText
    match name
      "to_string" => return MadeVal(state: s, value: v)
      "trim" => return str_out(c, s, "s_trim", vs)
      "parse_int" => return builtin_parse(c, s, vs, v)
      "chars" =>
        m = str_addr(s, v)
        a = m.value
        return builtin_list(c, call_r(c, m.state, "s_chars", [a]), KList(item: KText), vs)
      _ => _ = v
  if v.kind is KInt
    if name == "to_string"
      g = temp(s, KText)
      return builtin_text(c, g, last_place(g), "s_int", v)
    if name == "char"
      return builtin_char(c, s, v)
  if is_list(v.kind)
    if name == "distinct"
      e = el(c, s, item_kind(v.kind))
      number = e.value
      return builtin_list(c, call_r(c, e.state, "l_distinct", [opnd(v), Imm(value: number)]), v.kind, vs)
    if name == "sum" && item_kind(v.kind) is KInt
      return builtin_sum(s, vs, v)
  return builtin_dyn(c, s, name, arity, vs)

fn builtin_two(c: Ctx, s: Low, name: String, arity: Int, vs: List<Val>, x: Val, y: Val) -> MadeVal
  if name == "get"
    m = two_seen(c, s, vs)
    a = m.left
    b = m.right
    used = m.used
    out = dyn_out(m.state)
    to = out.at
    o = out.address
    g = try_call(c, out.state, "map_get_", [o, a, b])
    return owned(c, all_done(g, used), KDyn, AtMemory(at: to))
  if name == "has_key"
    m = two_seen(c, s, vs)
    a = m.left
    b = m.right
    used = m.used
    g = try_call(c, m.state, "map_has_", [a, b])
    r = last_reg(g)
    return MadeVal(state: all_done(g, used), value: bool_val(r))
  if x.kind is KText && y.kind is KText && contains(["contains", "starts_with", "split"], name)
    m = str_addr(s, x)
    a = m.value
    n = str_addr(m.state, y)
    b = n.value
    if name == "split"
      return builtin_list(c, call_r(c, n.state, "s_split", [a, b]), KList(item: KText), vs)
    var test = "s_starts"
    if name == "contains"
      test = "s_has"
    g = call_b(c, n.state, test, [a, b])
    r = last_reg(g)
    return MadeVal(state: all_done(g, vs), value: bool_val(r))
  if name == "contains" && is_list(x.kind)
    k = item_kind(x.kind)
    if k is not KNever && (k is KDyn || y.kind == k)
      return builtin_has(c, s, x, y, k)
  if name == "join" && x.kind == KList(item: KText) && y.kind is KText
    m = str_addr(s, y)
    b = m.value
    var g = temp(m.state, KText)
    to = last_place(g)
    a = addr_of(g, to)
    g = call(c, addr(g, to), "s_join", [a, opnd(x), b])
    w = owned(c, g, KText, AtMemory(at: to))
    v = w.value
    return MadeVal(state: all_done(w.state, vs), value: v)
  return builtin_dyn(c, s, name, arity, vs)

fn builtin_parse(c: Ctx, s: Low, vs: List<Val>, v: Val) -> MadeVal
  m = str_addr(s, v)
  a = m.value
  out = dyn_out(m.state)
  to = out.at
  o = out.address
  w = owned(c, call(c, out.state, "s_parse", [o, a]), KDyn, AtMemory(at: to))
  got = w.value
  return MadeVal(state: all_done(w.state, vs), value: got)

// Lista z pomocnika wywołanego tuż przed: jest w last_reg.
fn builtin_list(c: Ctx, s: Low, k: Kind, vs: List<Val>) -> MadeVal
  w = owned(c, s, k, AtOperand(value: InReg(reg: last_reg(s))))
  v = w.value
  return MadeVal(state: all_done(w.state, vs), value: v)

fn builtin_text(c: Ctx, s: Low, to: Memory, name: String, v: Val) -> MadeVal
  a = addr_of(s, to)
  g = addr(s, to)
  if name == "s_char"
    return owned(c, try_call(c, g, name, [a, opnd(v)]), KText, AtMemory(at: to))
  return owned(c, call(c, g, name, [a, opnd(v)]), KText, AtMemory(at: to))

fn builtin_char(c: Ctx, s: Low, v: Val) -> MadeVal
  match opnd(v)
    Imm n =>
      if n.value >= 0 && n.value <= 1114111 && (n.value < 55296 || n.value > 57343)
        return text(s, char(n.value))
    _ => _ = v
  g = temp(s, KText)
  return builtin_text(c, g, last_place(g), "s_char", v)

fn builtin_has(c: Ctx, s: Low, l: Val, v: Val, k: Kind) -> MadeVal
  w = coerce(c, s, v, k)
  y = w.value
  z = sure(w.state, y)
  x = z.value
  m = cell_at(z.state, x)
  from = m.value
  a = addr_of(m.state, from)
  e = el(c, addr(m.state, from), k)
  number = e.value
  g = call_b(c, e.state, "l_has", [opnd(l), a, Imm(value: number)])
  r = last_reg(g)
  return MadeVal(state: done(done(g, x), l), value: bool_val(r))

fn builtin_sum(s: Low, vs: List<Val>, l: Val) -> MadeVal
  sum = next_reg(s)
  h = each_begin(int_ins(s, LoadInt(d: sum, value: 0)), l)
  loop = h.value
  m = load(h.state, loop.item, KInt)
  x = m.value
  var g = ins(m.state, IntOp(op: AluAdd, d: sum, left: sum, right: opnd(x)))
  id = clean_id(g)
  g = ins(risk(g), CheckInt(reg: sum, low: true, high: true, clean: id))
  return MadeVal(state: all_done(each_end(g, loop), vs), value: int_val(sum))

// Pozostałe funkcje liczy runtime na wartościach Dyn.
fn builtin_dyn(c: Ctx, s: Low, name: String, arity: Int, vs: List<Val>) -> MadeVal
  k = builtin_kind(name, vs)
  help = "b_" + name + "_"
  if not has_key(c.helps, help)
    return MadeVal(state: cannot(s, "funkcja " + name), value: unit_val())
  var all = vs
  while len(all) < arity
    all = all + [unit_val()]
  m = dyn_call(c, s, help, all)
  v = m.value
  return coerce(c, m.state, v, k)

fn builtin_kind(name: String, vs: List<Val>) -> Kind
  if contains(["to_string", "to_json", "trim", "lower", "upper", "remove", "drop_prefix", "pad_left", "join", "char", "to_hex"], name)
    return KText
  if contains(["has_key", "starts_with", "contains", "matches", "only_digits", "nip_checksum_ok", "valid_email"], name)
    return KBool
  if contains(["segments", "split", "chars"], name)
    return KList(item: KText)
  if name == "bytes" || name == "to_bytes"
    return KBytes
  if name == "distinct" && len(vs) > 0 && is_list(at(vs, 0).kind)
    return at(vs, 0).kind
  if name == "replace_at" && len(vs) > 0 && at(vs, 0).kind is not KNever
    return at(vs, 0).kind
  return KDyn

// call.rs:617
fn all_done(s: Low, vs: List<Val>) -> Low
  var g = s
  var i = len(vs)
  while i > 0
    i = i - 1
    g = done(g, at(vs, i))
  return g

// Adresy dwóch wartości i one same (used), do zwolnienia po użyciu.
// call.rs:626
fn two_seen(c: Ctx, s: Low, vs: List<Val>) -> MadeTwo
  a = seen(c, s, at(vs, 0))
  first = a.value
  left = a.address
  b = seen(c, a.state, at(vs, 1))
  second = b.value
  right = b.address
  return MadeTwo(state: b.state, left: left, right: right, used: [first, second])

// Pomocnik (*wynik Str, *Str…).
// call.rs:633
fn str_out(c: Ctx, s: Low, name: String, vs: List<Val>) -> MadeVal
  var g = temp(s, KText)
  to = last_place(g)
  var args = [addr_of(g, to)]
  g = addr(g, to)
  for v in vs
    m = str_addr(g, v)
    a = m.value
    g = m.state
    args = args + [a]
  w = owned(c, call(c, g, name, args), KText, AtMemory(at: to))
  v = w.value
  return MadeVal(state: all_done(w.state, vs), value: v)

// call.rs:644
fn cell_at(s: Low, v: Val) -> MadeMemory
  if v.kind is not KBool
    return mem(s, v)
  g = temp_place(s, 16)
  m = last_place(g)
  return MadeMemory(state: store(g, v.at, KBool, m), value: m)

// call.rs:653
fn len_of(c: Ctx, s: Low, v: Val) -> MadeVal
  var g = s
  match v.kind
    KList => g = vec_len(g, v)
    KBytes => g = vec_len(g, v)
    KText =>
      m = str_addr(g, v)
      a = m.value
      g = call_r(c, m.state, "s_len", [a])
    _ =>
      d = dyn_call(c, g, "b_len_", [v])
      x = d.value
      return coerce(c, d.state, x, KInt)
  r = last_reg(g)
  return MadeVal(state: done(g, v), value: within(int_val(r), 0, 281474976710656))

fn vec_len(s: Low, v: Val) -> Low
  o = opnd(v)
  return list_len(reg(s, o), reg_of(s, o))

// Element listy. Z listy, którą trzyma ktoś inny, jest tylko czytany.
// call.rs:672 (at)
fn at_call(c: Ctx, s: Low, l: Val, i: Val) -> MadeVal
  if l.kind is KBytes && i.kind is KInt
    return at_call_byte(c, s, l, i)
  k = item_kind(l.kind)
  if not is_list(l.kind) || i.kind is not KInt
    d = dyn_call(c, s, "b_at_", [l, i])
    v = d.value
    return coerce(c, d.state, v, k)
  if k is KNever
    // Lista zawsze pusta albo taka, której rodzaju ta próba jeszcze nie zna: zostaje sam błąd. Rodzaj Dyn
    // zostałby przy zmiennej na zawsze.
    d = dyn_call(c, s, "b_at_", [l, i])
    v = d.value
    return MadeVal(state: done(d.state, v), value: never_val())
  r = reg_of(s, opnd(l))
  var g = reg(s, opnd(l))
  n = reg_of(g, opnd(i))
  g = list_len(reg(g, opnd(i)), r)
  size = last_reg(g)
  id = clean_id(g)
  g = ins(risk(g), Trap(cc: CcHs, left: n, right: InReg(reg: size), why: WhyAt(index: n, length: size), clean: id))
  g = items_at(g, r)
  m = elem_at(g, last_reg(g), n, k)
  from = m.value
  x = load(m.state, from, k)
  v = x.value
  if l.tok == 0
    return MadeVal(state: x.state, value: v)
  w = own_val(c, x.state, v)
  kept = w.value
  return MadeVal(state: done(w.state, l), value: kept)

fn at_call_byte(c: Ctx, s: Low, l: Val, i: Val) -> MadeVal
  b = reg_of(s, opnd(l))
  var g = reg(s, opnd(l))
  n = reg_of(g, opnd(i))
  g = list_len(reg(g, opnd(i)), b)
  size = last_reg(g)
  d = next_reg(g)
  g = new_int(g)
  yes = next_label(g)
  no = yes + 1
  end = yes + 2
  g = start(br(labels(g, 3), CcLo, n, InReg(reg: size), yes, no), no)
  h = aside_of(g)
  g = try_call(c, g, "byte", [InReg(reg: b), InReg(reg: n)])
  g = call_r(c, g, "v_orblock", [])
  g = start(aside_end(fail(g, last_reg(g)), h), yes)
  g = items_at(g, b)
  g = ins(g, LoadIndex(size: SizeB, d: d, base: last_reg(g), index: n))
  g = start(jmp(g, end), end)
  return MadeVal(state: done(g, l), value: within(int_val(d), 0, 255))

// Lista albo bajty z nową wartością na pozycji i. Gdy nikt inny ich nie trzyma, zmieniają się w miejscu.
// call.rs:720 (replace_at)
fn replace_call(c: Ctx, s: Low, vs: List<Val>) -> MadeVal
  l = at(vs, 0)
  v = at(vs, 2)
  if l.kind is KBytes
    // Bajt leży w pamięci tak jak Bool.
    return replace_item(c, s, [l, at(vs, 1), v], KBytes, KBool)
  j = join_kinds(s, l.kind, list_kind(s.kinds, v.kind))
  k = j.value
  item = item_kind(k)
  m = coerce(c, j.state, l, k)
  xs = m.value
  n = coerce(c, m.state, v, item)
  x = n.value
  return replace_item(c, n.state, [xs, at(vs, 1), x], k, item)

fn replace_item(c: Ctx, s: Low, vs: List<Val>, k: Kind, item: Kind) -> MadeVal
  m = own_val(c, s, at(vs, 0))
  l = m.value
  n = sure(m.state, at(vs, 2))
  v = n.value
  from = reg_of(n.state, opnd(l))
  var g = reg(n.state, opnd(l))
  i = reg_of(g, opnd(at(vs, 1)))
  g = reg(g, opnd(at(vs, 1)))
  r = next_reg(g)
  g = list_len(int_ins(g, Move(d: r, from: from)), from)
  size = last_reg(g)
  yes = next_label(g)
  slow = yes + 1
  end = yes + 2
  g = labels(g, 3)
  if k is KBytes && (v.lo < 0 || v.hi > 255)
    x = reg_of(g, opnd(v))
    g = labels(reg(g, opnd(v)), 1)
    g = start(br(g, CcLs, x, Imm(value: 255), end + 1, slow), end + 1)
  g = start(br(g, CcLo, i, InReg(reg: size), yes, slow), yes)
  g = start(if_only(g, from, end, slow), slow)
  if k is KBytes
    g = try_call(c, g, "bytes_set", [InReg(reg: from), InReg(reg: i), opnd(v)])
  else
    e = el(c, g, item)
    number = e.value
    g = try_call(c, e.state, "l_set", [InReg(reg: from), InReg(reg: i), Imm(value: number)])
  g = ins(g, Move(d: r, from: last_reg(g)))
  g = start(jmp(g, end), end)
  // Dalej nic nie może się nie udać, więc między własnością a zapisem nie ma błędów.
  o = own(c, own(c, g, l).state, v)
  got = o.value
  g = items_at(o.state, r)
  p = elem_at(g, last_reg(g), i, item)
  to = p.value
  g = p.state
  if not is_scalar(item)
    d = rep(c, g, item)
    id = d.value
    g = ins(d.state, ReleaseMemory(at: to, rep: id))
  return owned(c, store(g, got, item, to), k, AtOperand(value: InReg(reg: r)))

// call.rs:764 (bits)
fn bits_call(c: Ctx, s: Low, name: String, a: Val, b: Val) -> MadeVal
  op = bits_call_op(name)
  x = reg_of(s, opnd(a))
  var g = reg(s, opnd(a))
  y = opnd(b)
  // Szybka droga: liczby nieujemne, a przesunięcie w lewo mieści się w zakresie.
  var top = facts.max_safe()
  if op >= 3
    if b.lo != b.hi || b.lo < 0 || b.lo >= 53
      g = try_call(c, g, "i_op", [Imm(value: op), InReg(reg: x), y])
      r = last_reg(g)
      return MadeVal(state: g, value: within(int_val(r), 0, facts.max_safe()))
    if op == 3
      top = shift_right(top, b.lo)
  d = next_reg(g)
  g = new_int(g)
  yes = next_label(g)
  slow = yes + 1
  end = yes + 2
  g = labels(g, 3)
  if a.lo < 0 || b.lo < 0 || a.hi > top
    var t = x
    if op < 3 && b.lo < 0
      t = next_reg(g)
      g = int_ins(g, IntOp(op: AluOr, d: t, left: x, right: y))
    if top == facts.max_safe()
      g = br(g, CcGe, t, Imm(value: 0), yes, slow)
    else
      g = br(g, CcLs, t, Imm(value: top), yes, slow)
    g = try_call(c, start(g, slow), "i_op", [Imm(value: op), InReg(reg: x), y])
    g = ins(g, Move(d: d, from: last_reg(g)))
    g = start(jmp(g, end), yes)
  g = ins(g, IntOp(op: at([AluAnd, AluOr, AluXor, AluShl, AluShr], op), d: d, left: x, right: y))
  return MadeVal(state: start(jmp(g, end), end), value: within(int_val(d), 0, bits_call_top(op, a, b, top)))

fn bits_call_op(name: String) -> Int
  match name
    "bit_and" => return 0
    "bit_or" => return 1
    "bit_xor" => return 2
    "shift_left" => return 3
    _ => return 4

// Największy możliwy wynik. Przesunięcie (op 3 i 4) jest tu zawsze stałą.
fn bits_call_top(op: Int, a: Val, b: Val, top: Int) -> Int
  example bits_call_top(0, within(int_val(1), 0, 255), within(int_val(2), 0, 15), 4294967295) == 15
  example bits_call_top(1, within(int_val(1), 0, 5), within(int_val(2), 0, 8), 4294967295) == 15
  example bits_call_top(3, within(int_val(1), 0, 3), within(int_val(2), 4, 4), 4294967295) == 48

  if a.lo < 0
    return facts.max_safe()
  if op == 4
    return shift_right(a.hi, b.lo)
  if op == 3 && a.hi <= top
    return shift_left(a.hi, b.lo)
  if op == 3 || b.lo < 0
    return facts.max_safe()
  if op == 0
    if a.hi < b.hi
      return a.hi
    return b.hi
  var ones = 0
  while ones < a.hi || ones < b.hi
    ones = ones * 2 + 1
  return ones

// call.rs:808 (number)
fn number_call(c: Ctx, s: Low, name: String, v: Val) -> MadeVal
  var g = s
  var w = v
  if v.kind is KInt && (name == "to_float" || name == "sqrt")
    m = coerce(c, g, v, KFloat)
    w = m.value
    g = m.state
  m = sure(g, w)
  x = m.value
  if x.kind is KFloat
    match name
      "to_float" => return m
      "sqrt" => return number_call_sqrt(c, m.state, x)
      "floor" => return number_call_floor(c, m.state, x)
      _ =>
        d = next_reg(m.state)
        y = new_val(KFloat, AtFloat(reg: d), 0)
        return MadeVal(state: float_ins(m.state, FloatUnary(op: FloatAbs, d: d, value: float_reg(x))), value: y)
  if x.kind is KInt
    if name == "floor" || x.lo >= 0
      return m
    return number_call_abs(m.state, x)
  var k = KFloat as Kind
  if name == "floor"
    k = KInt
  if name == "abs"
    k = KDyn
  r = dyn_call(c, m.state, "b_" + name + "_", [x])
  y = r.value
  return coerce(c, r.state, y, k)

fn number_call_sqrt(c: Ctx, s: Low, v: Val) -> MadeVal
  x = float_reg(v)
  m = flt(s, 0.0)
  z = float_reg(m.value)
  var g = m.state
  no = next_label(g)
  yes = no + 1
  g = start(fbr(labels(g, 2), CcLt, x, z, no, yes), no)
  h = aside_of(g)
  g = start(aside_end(refuse(c, g, "b_sqrt_", v), h), yes)
  d = next_reg(g)
  g = float_ins(g, FloatUnary(op: FloatSqrt, d: d, value: x))
  return MadeVal(state: g, value: new_val(KFloat, AtFloat(reg: d), 0))

fn number_call_floor(c: Ctx, s: Low, v: Val) -> MadeVal
  d = next_reg(s)
  t = d + 1
  var g = ins(new_int(new_int(s)), FloorOf(d: d, value: float_reg(v)))
  g = ins(g, IntOp(op: AluAdd, d: t, left: d, right: Imm(value: facts.max_safe())))
  no = next_label(g)
  yes = no + 1
  // Dwa razy największy Int.
  g = start(br(labels(g, 2), CcHi, t, wide(4194303, 4294967294), no, yes), no)
  h = aside_of(g)
  g = start(aside_end(refuse(c, g, "b_floor_", v), h), yes)
  return MadeVal(state: g, value: int_val(d))

fn number_call_abs(s: Low, v: Val) -> MadeVal
  x = reg_of(s, opnd(v))
  var g = reg(s, opnd(v))
  d = next_reg(g)
  g = int_ins(g, Move(d: d, from: x))
  no = next_label(g)
  end = no + 1
  g = start(br(labels(g, 2), CcLt, x, Imm(value: 0), no, end), no)
  z = next_reg(g)
  g = int_ins(g, LoadInt(d: z, value: 0))
  g = ins(g, IntOp(op: AluSub, d: d, left: z, right: InReg(reg: x)))
  return MadeVal(state: start(jmp(g, end), end), value: within(int_val(d), 0, facts.max_safe()))

// call.rs:869
fn refuse(c: Ctx, s: Low, name: String, v: Val) -> Low
  m = dyn_call(c, s, name, [v])
  x = m.value
  g = call_r(c, done(m.state, x), "v_orblock", [])
  return fail(g, last_reg(g))

// call.rs:876
fn take_value(c: Ctx, s: Low, map: Expr, key: Expr) -> MadeMaybeVal
  var owner = map
  var name = ""
  match map.kind
    FieldOf f =>
      owner = f.object
      name = f.name
    _ => _ = map
  match owner.kind
    Ident n =>
      i = find(s, n.name)
      if i >= 0 && var_at(s, i).tok != 0
        return take_value_in(c, s, i, name, key)
    _ => _ = owner
  return MadeMaybeVal(state: s, value: NoVal)

// Słownik leży w zmiennej i albo w jej polu name (pusty: w samej zmiennej).
fn take_value_in(c: Ctx, s: Low, i: Int, name: String, key: Expr) -> MadeMaybeVal
  x = var_at(s, i)
  var offset = -1
  var g = s
  if name != ""
    m = rec_field(c, g, x.kind, name)
    match m.value
      LayoutField f =>
        if f.kind is KDyn
          offset = f.offset
      NoField => _ = name
    g = m.state
  if offset < 0 && x.kind is not KDyn
    return MadeMaybeVal(state: g, value: NoVal)
  k = ex(c, g, key)
  v = k.value
  a = seen(c, k.state, v)
  used = a.value
  at_key = a.address
  o = dyn_out(a.state)
  to = o.at
  out = o.address
  if offset >= 0
    g = take_value_field(c, o.state, i, offset, out, at_key)
  else
    m = mem_at(o.state, x.at, KDyn)
    place = m.value
    p = addr_of(m.state, place)
    g = addr(m.state, place)
    if name == ""
      g = try_call(c, g, "map_take_", [out, p, at_key])
    else
      t = text_desc(g, name)
      d = t.value
      g = try_call(c, t.state, "map_ftake", [out, p, at_key, Imm(value: d)])
  w = owned(c, done(g, used), KDyn, AtMemory(at: to))
  got = w.value
  return MadeMaybeVal(state: w.state, value: got)

fn take_value_field(c: Ctx, s: Low, i: Int, offset: Int, out: Operand, at_key: Operand) -> Low
  o = opnd(read_var(s, i))
  r = reg_of(s, o)
  m = RegAt(reg: r, offset: offset)
  var g = reg(s, o)
  p = addr_of(g, m)
  g = addr(g, m)
  one = next_label(g)
  many = one + 1
  end = one + 2
  g = start(if_only(labels(g, 3), r, one, many), one)
  g = start(jmp(try_call(c, g, "map_take_", [out, p, at_key]), end), many)
  return start(jmp(try_call(c, g, "map_get_", [out, p, at_key]), end), end)

// call.rs:921 (sort_by)
fn sort_call(c: Ctx, s: Low, xs: Expr, f: Expr, param: String, body: LambdaBody) -> MadeVal
  inner = drop_key(moves.expr_names(f), param)
  m = source(c, mark_lambda(s, param, body), xs, inner)
  from = m.value
  n = listed(c, m.state, from)
  l = n.value
  e = el(c, n.state, item_kind(l.kind))
  number = e.value
  if sort_call_same(param, body) && (item_kind(l.kind) is KInt || item_kind(l.kind) is KText)
    o = own(c, e.state, l)
    all = o.value
    g = call_r(c, o.state, "l_same", [self_opnd(new_val(l.kind, all, 0)), Imm(value: number)])
    return owned(c, g, l.kind, AtOperand(value: InReg(reg: last_reg(g))))
  return sort_call_keys(c, e.state, l, f, number)

// Czy lambda oddaje sam parametr.
fn sort_call_same(param: String, body: LambdaBody) -> Bool
  match body
    ExprBody x => return x.value.kind == Ident(name: param)
    BlockBody => return false

fn sort_call_keys(c: Ctx, s: Low, l: Val, f: Expr, number: Int) -> MadeVal
  // Klucze liczą się po kolei, zanim cokolwiek zmieni miejsce.
  m = mapped(c, s, (l with tok: 0), f)
  ks = m.value
  e = el(c, m.state, item_kind(ks.kind))
  by = e.value
  o = own_val(c, e.state, l)
  xs = o.value
  g = try_call(c, let_go(o.state, xs.tok), "l_sort", [self_opnd(xs), Imm(value: number), self_opnd(ks), Imm(value: by)])
  w = owned(c, g, l.kind, AtOperand(value: InReg(reg: last_reg(g))))
  v = w.value
  return MadeVal(state: done(w.state, ks), value: v)

// call.rs:948
fn self_opnd(v: Val) -> Operand
  match v.at
    AtOperand o => return o.value
    _ => return Imm(value: 0)
