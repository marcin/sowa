// flow.rs:13
fn stmts(c: Ctx, s: Low, steps: List<Stmt>) -> Low
  var g = s
  for x in steps
    temps = temp_count(g)
    g = end_temps(stmt(c, g, x), temps)
  return g

// flow.rs:20
fn block(c: Ctx, s: Low, steps: List<Stmt>) -> Low
  return close_scope(stmts(c, open_scope(s), steps))

// flow.rs:26
fn stmt(c: Ctx, s: Low, x: Stmt) -> Low
  match x
    SetStmt a => return set_stmt(c, s, a.name, a.is_var, a.value)
    ReturnStmt r =>
      match r.value
        NoExpr => return return_value(c, s, unit_val())
        Expr e =>
          m = ex(c, s, e)
          v = m.value
          return return_value(c, m.state, v)
    ExprStmt e =>
      m = ex(c, s, e.value)
      v = m.value
      return done(m.state, v)
    IfStmt i => return if_stmt(c, s, i.cond, i.then, i.otherwise)
    WhileStmt w =>
      m = copy_steps(c, s, w.cond, w.body)
      if m.value
        return m.state
      return while_stmt(c, m.state, w.cond, w.body)
    ForStmt f =>
      match lines_call(f.list)
        NoLines => return for_list(c, s, note_key(f.list.id, 2), f.name, f.list, f.body)
        Lines l => return for_lines(c, s, note_key(f.list.id, 2), f.name, l.call, l.tried, f.body)
    MatchStmt m => return match_stmt(c, s, m.subjects, m.arms, m.line)

fn set_stmt(c: Ctx, s: Low, name: String, is_var: Bool, value: Expr) -> Low
  var g = s
  if not is_var
    m = append_to(c, g, name, value)
    if m.value
      return m.state
    g = m.state
  r = ex(c, g, value)
  v = r.value
  g = r.state
  if not is_var
    i = find(g, name)
    if i >= 0
      return assign(c, g, i, v)
  key = note_key(value.id, 2)
  if v.tok == 0 && not is_scalar(v.kind) && not v.konst && is_steady(v.at) && has_key(g.views, value.id)
    n = note(g, key, v.kind)
    k = n.value
    g = n.state
    if k == v.kind
      return borrow_var(g, name, key, k, v.at)
  return declare(c, g, name, key, v)

fn is_steady(a: At) -> Bool
  match a
    AtOperand => return true
    AtMemory m => return m.at is RegAt
    _ => return false

fn if_stmt(c: Ctx, s: Low, test: Expr, then: List<Stmt>, otherwise: MaybeBody) -> Low
  yes = next_label(s)
  no = yes + 1
  end = yes + 2
  var g = cond(c, labels(s, 3), test, yes, no)
  var w = ways_of(g, end)
  g = block(c, start(way_begin(g, w), yes), then)
  w = way_done(g, w)
  g = way_end(g, w)
  g = start(way_begin(g, w), no)
  match otherwise
    Body b => g = block(c, g, b.steps)
    NoBody => _ = no
  w = way_done(g, w)
  g = way_end(g, w)
  return start(ways_end(g, w), end)

fn while_stmt(c: Ctx, s: Low, test: Expr, body: List<Stmt>) -> Low
  var g = before_loop(s, body)
  from = empties(g)
  top = next_label(g)
  go = top + 1
  end = top + 2
  g = start(deeper(jmp(labels(g, 3), top), 1), top)
  temps = temp_count(g)
  g = end_temps(cond(c, g, test, go, end), temps)
  g = block(c, start(g, go), body)
  return start(set_empties(deeper(jmp(g, top), -1), from), end)

// ast.rs:333
fn lines_call(e: Expr) -> MaybeLines
  match e.kind
    TryOp t => return lines_of(t.value, true)
    _ => return lines_of(e, false)

fn lines_of(e: Expr, tried: Bool) -> MaybeLines
  match e.kind
    MethodCall m =>
      if m.name == "lines" || m.name == "chunks"
        return Lines(call: e, tried: tried)
      return NoLines
    _ => return NoLines

// flow.rs:95
fn text_var(s: Low, name: String) -> Int
  i = find(s, name)
  if i < 0
    return -1
  v = var_at(s, i)
  if v.kind is KText && v.tok != 0 && v.at is AtMemory
    return i
  return -1

// `x = x + a + b`, gdy to ostatni odczyt starego x: dopisujemy do tekstu w zmiennej. Fałsz: nic się nie stało.
// flow.rs:102
fn append_to(c: Ctx, s: Low, name: String, e: Expr) -> MadeBool
  old = append_to_old(e)
  i = text_var(s, name)
  if old.id == e.id || i < 0 || not moves.moved(old, s.moved) || old.kind != Ident(name: name)
    return MadeBool(state: s, value: false)
  m = plus(c, (s with stay_expr: old.id, stay_var: i), e)
  vs = m.value
  a = at(vs, 0)
  stays = m.state.stay_var >= 0 && len(vs) > 1 && a.tok == 0 && a.at == var_at(m.state, i).at
  var g = m.state with stay_expr: -1, stay_var: -1
  if stays
    var rest = []
    var n = 1
    while n < len(vs)
      rest = rest + [at(vs, n)]
      n = n + 1
    g = grow(c, g, a, rest)
    return MadeBool(state: (g with scopes: set_full(g.scopes, var_at(g, i).tok)), value: true)
  w = glue(c, g, vs, true)
  v = w.value
  return MadeBool(state: assign(c, w.state, i, v), value: true)

// Pierwsza wartość w `a + b + c`.
fn append_to_old(e: Expr) -> Expr
  match e.kind
    Binary x =>
      if x.op == "+"
        return append_to_old(x.left)
      return e
    _ => return e

// Pętla, która dopisuje kolejne teksty z listy: jedno wywołanie. Fałsz: nic się nie stało.
// flow.rs:128 (copy_loop)
fn copy_steps(c: Ctx, s: Low, test: Expr, body: List<Stmt>) -> MadeBool
  match facts.copy_loop(test, body, c.env)
    facts.NoCopyLoop => return MadeBool(state: s, value: false)
    facts.CopyLoop l =>
      out = text_var(s, l.out)
      i = find(s, l.index)
      xs = find(s, l.xs)
      if out < 0 || i < 0 || xs < 0 || l.list || not moves.moved(l.old, s.moved)
        return MadeBool(state: s, value: false)
      if not (var_at(s, i).kind is KInt) || var_at(s, xs).kind != KList(item: KText)
        return MadeBool(state: s, value: false)
      return copy_steps_call(c, s, l.end, out, i, xs)

fn copy_steps_call(c: Ctx, s: Low, limit: Expr, out: Int, i: Int, xs: Int) -> MadeBool
  m = ex(c, s, limit)
  raw = m.value
  r = sure(m.state, raw)
  end = r.value
  var g = r.state
  if not (end.kind is KInt)
    return MadeBool(state: done(g, end), value: false)
  to = str_addr(g, read_var(g, out))
  address = to.value
  g = to.state
  o = opnd(read_var(g, xs))
  l = reg_of(g, o)
  g = try_call(c, reg(g, o), "s_all", [address, InReg(reg: l), opnd(read_var(g, i)), opnd(end)])
  n = last_reg(g)
  g = done(g, end)
  g = g with scopes: set_full(g.scopes, var_at(g, out).tok)
  return MadeBool(state: assign(c, g, i, int_val(n)), value: true)

// flow.rs:151
fn root(e: Expr) -> String
  match e.kind
    Ident n => return n.name
    FieldOf f => return root(f.object)
    Call x =>
      if x.name == "at" && len(x.args) == 2
        return root(at(x.args, 0).value)
      return ""
    _ => return ""

// Wartość wyrażenia e, którą pętla czyta przez cały czas. Zostaje w zmiennej, gdy pętla tej zmiennej
// nie zmienia.
// flow.rs:161
fn still(c: Ctx, s: Low, e: Expr, v: Val, set: moves.Names, body: List<Stmt>) -> MadeVal
  name = root(e)
  if v.tok != 0 || v.konst || name != "" && not has_key(set, name) && not moves.taken_any(body, name, s.moved)
    return MadeVal(state: s, value: v)
  return own_val(c, s, v)

// flow.rs:168
fn for_list(c: Ctx, s: Low, key: Int, name: String, list: Expr, body: List<Stmt>) -> Low
  set = moves.assigned(body)
  var g = s
  var all = never_val()
  // Znaki i kawałki tekstu bierzemy po jednym, bez budowania listy.
  match for_list_text(c, list)
    NoExpr =>
      m = ex(c, g, list)
      all = m.value
      g = m.state
    Expr t =>
      m = ex(c, g, t)
      v = m.value
      g = m.state
      sep = for_list_sep(list)
      if v.kind is KText
        w = still(c, g, t, v, set, body)
        x = w.value
        return for_text(c, w.state, key, name, x, sep, body)
      r = for_list_split(c, g, v, sep)
      all = r.value
      g = r.state
  a = listed(c, g, all)
  some = a.value
  b = still(c, a.state, list, some, set, body)
  l = b.value
  g = before_loop(b.state, body)
  from = empties(g)
  o = sole(g, l)
  only = o.value
  g = o.state
  taken = moves.taken_any(body, name, g.moved)
  h = each_begin(g, l)
  loop = h.value
  g = element(c, open_scope(h.state), name, key, item_kind(l.kind), loop.item, only, has_key(set, name), taken)
  g = each_end(close_scope(stmts(c, g, body)), loop)
  return done(set_empties(g, from), l)

// Tekst, po którego znakach albo kawałkach idzie pętla.
fn for_list_text(c: Ctx, list: Expr) -> MaybeExpr
  match list.kind
    Call x =>
      if has_key(c.sig_ids, x.name)
        return NoExpr
      if x.name == "chars" && len(x.args) == 1 || x.name == "split" && for_list_sep(list) != ""
        return at(x.args, 0).value
      return NoExpr
    _ => return NoExpr

// Stała, na której `split` dzieli tekst. Pusta: znaki albo dzielenie w czasie działania.
fn for_list_sep(list: Expr) -> String
  match list.kind
    Call x =>
      if x.name != "split" || len(x.args) != 2
        return ""
      match at(x.args, 1).value.kind
        StrLit t => return t.text
        _ => return ""
    _ => return ""

fn for_list_split(c: Ctx, s: Low, v: Val, sep: String) -> MadeVal
  if sep == ""
    return dyn_call(c, s, "b_chars_", [v])
  m = text(s, sep)
  p = m.value
  return dyn_call(c, m.state, "b_split_", [v, p])

// flow.rs:213
fn for_text(c: Ctx, s: Low, key: Int, name: String, v: Val, sep: String, body: List<Stmt>) -> Low
  w = mem(s, v)
  m = w.value
  // Początek i długość: krótki tekst leży w samej wartości.
  p = next_reg(w.state)
  n = p + 1
  var g = for_text_range(new_int(new_int(w.state)), m, p, n, sep)
  // Miejsce następnego kawałka; po ostatnim −1.
  i = next_reg(g)
  g = before_loop(int_ins(g, LoadInt(d: i, value: 0)), body)
  from = empties(g)
  top = next_label(g)
  go = top + 1
  end = top + 2
  g = start(deeper(jmp(labels(g, 3), top), 1), top)
  temps = temp_count(g)
  // Miejsce zmiennej, a nie tymczasowe: te są do użycia ponownie już po pierwszej instrukcji.
  g = place(g, size_of(KText))
  x = last_place(g)
  if sep == ""
    g = for_text_char(c, g, x, p, n, i, go, end)
  else
    g = for_text_piece(c, g, x, m, p, n, i, go, end)
  g = open_scope(start(g, go))
  r = note(g, key, KText)
  if r.value is KText
    g = add_var(c, r.state, name, key, KText, AtMemory(at: x))
  else
    o = owned(c, r.state, KText, AtMemory(at: x))
    piece = o.value
    g = declare(c, o.state, name, key, piece)
  g = end_temps(close_scope(stmts(c, g, body)), temps)
  g = set_empties(deeper(jmp(g, top), -1), from)
  return done(start(g, end), v)

// Rejestry p i n: początek i długość tekstu w m, a gdy jest sep, to jego.
fn for_text_range(s: Low, m: Memory, p: Int, n: Int, sep: String) -> Low
  long = next_label(s)
  ready = long + 1
  if sep != ""
    o = text_offset(labels(s, 2), sep)
    offset = o.value
    return ins(ins(o.state, DataAt(d: p, offset: offset)), LoadInt(d: n, value: len(to_bytes(sep))))
  short = long + 2
  var g = ins(labels(s, 3), Load(size: SizeB, d: n, at: past(m, 15)))
  g = start(br(g, CcLo, n, Imm(value: 16), short, long), short)
  g = start(jmp(ins(g, AddressOf(d: p, at: m)), ready), long)
  g = ins(g, Load(size: SizeX, d: p, at: m))
  g = ins(g, Load(size: SizeW, d: n, at: past(m, 8)))
  return start(jmp(g, ready), ready)

fn for_text_char(c: Ctx, s: Low, x: Memory, p: Int, n: Int, i: Int, go: Int, end: Int) -> Low
  some = next_label(s)
  one = some + 1
  more = some + 2
  var g = start(br(labels(s, 3), CcLt, i, InReg(reg: n), some, end), some)
  b = next_reg(g)
  g = int_ins(g, LoadIndex(size: SizeB, d: b, base: p, index: i))
  g = start(br(g, CcLo, b, Imm(value: 128), one, more), more)
  q = next_reg(g)
  g = int_ins(g, IntOp(op: AluAdd, d: q, left: p, right: InReg(reg: i)))
  o = addr_of(g, x)
  g = call_r(c, addr(g, x), "s_first", [o, InReg(reg: q)])
  g = ins(g, IntOp(op: AluAdd, d: i, left: i, right: InReg(reg: last_reg(g))))
  g = start(jmp(g, go), one)
  g = ins(g, Store(size: SizeX, value: InReg(reg: b), at: x))
  g = ins(g, Store(size: SizeX, value: wide(16777216, 0), at: past(x, 8)))
  return jmp(ins(g, IntOp(op: AluAdd, d: i, left: i, right: Imm(value: 1))), go)

fn for_text_piece(c: Ctx, s: Low, x: Memory, m: Memory, p: Int, n: Int, i: Int, go: Int, end: Int) -> Low
  some = next_label(s)
  var g = start(br(labels(s, 1), CcGe, i, Imm(value: 0), some, end), some)
  o = addr_of(g, x)
  g = addr(g, x)
  t = addr_of(g, m)
  g = call_r(c, addr(g, m), "s_piece", [o, t, InReg(reg: i), InReg(reg: p), InReg(reg: n)])
  return jmp(ins(g, Move(d: i, from: last_reg(g))), go)

// flow.rs:293
fn element(c: Ctx, s: Low, name: String, key: Int, k: Kind, m: Memory, only: Int, set: Bool, taken: Bool) -> Low
  r = load(s, m, k)
  x = r.value
  n = note(r.state, key, k)
  same = n.value == k
  if (taken || set) && not is_scalar(k) && same
    o = taken_from(c, n.state, m, x, only)
    from = o.value
    f = fresh(o.state, k)
    to = f.value
    return add_var(c, put_at(f.state, from, k, to), name, key, k, to)
  if set || not same
    return declare(c, n.state, name, key, x)
  return borrow_var(n.state, name, key, k, x.at)

// flow.rs:308
fn for_lines(c: Ctx, s: Low, key: Int, name: String, call_: Expr, tried: Bool, body: List<Stmt>) -> Low
  match call_.kind
    MethodCall m =>
      r = in_order(c, s, [m.object] + m.args.map(a => a.value))
      vs = r.value
      types = for_lines_types(call_.id, m.types)
      d = call_desc(c, r.state, call_.line, m.name, vs, m.args.map(a => a.name), types)
      number = d.at
      all = d.vals
      a = array(c, d.state, all)
      p = a.value
      var item = KText
      if m.name == "chunks"
        item = KBytes
      return for_lines_read(c, a.state, key, name, number, p, tried, item, body)
    _ => return bug(s, "to nie wywołanie lines")

fn for_lines_types(id: Int, types: List<TypeExpr>) -> List<PlacedType>
  var out = []
  for t in types
    out = out + [placed(t, "e" + to_string(id) + ".t" + to_string(len(out)))]
  return out

fn for_lines_read(c: Ctx, s: Low, key: Int, name: String, d: Int, p: Operand, tried: Bool, item: Kind, body: List<Stmt>) -> Low
  b = dyn_out(s)
  bad = b.at
  o = b.address
  var g = try_call(c, b.state, "lines", [o, Imm(value: d), p])
  l = last_reg(g)
  ok = next_label(g)
  no = ok + 1
  g = start(br(labels(g, 2), CcNe, l, Imm(value: 0), ok, no), no)
  a = aside_of(g)
  if tried
    w = owned(c, g, KDyn, AtMemory(at: bad))
    v = w.value
    g = return_value(c, w.state, v)
  else
    g = call_r(c, g, "lines_bad", [o])
    g = fail(g, last_reg(g))
  g = start(aside_end(g, a), ok)
  w = owned(c, g, KLines, AtOperand(value: InReg(reg: l)))
  lines = w.value
  g = before_loop(w.state, body)
  from = empties(g)
  top = next_label(g)
  go = top + 1
  end = top + 2
  g = start(deeper(jmp(labels(g, 3), top), 1), top)
  temps = temp_count(g)
  n = next_item(c, g, lines, item)
  g = open_scope(start(br(n.state, CcNe, last_reg(n.state), Imm(value: 0), go, end), go))
  x = owned(c, g, item, n.at)
  v = x.value
  g = declare(c, x.state, name, key, v)
  g = end_temps(close_scope(stmts(c, g, body)), temps)
  g = set_empties(deeper(jmp(g, top), -1), from)
  return done(start(g, end), lines)

type NextItem
  state: Low
  at: At

fn next_item(c: Ctx, s: Low, lines: Val, item: Kind) -> NextItem
  if item is KBytes
    g = try_call(c, s, "chunks_next", [opnd(lines)])
    return NextItem(state: g, at: AtOperand(value: InReg(reg: last_reg(g))))
  g = temp(s, KText)
  line = last_place(g)
  t = addr_of(g, line)
  return NextItem(state: try_call(c, addr(g, line), "lines_next", [t, opnd(lines)]), at: AtMemory(at: line))

// flow.rs:357 (match_)
fn match_stmt(c: Ctx, s: Low, subjects: List<Expr>, arms: List<Arm>, line: Int) -> Low
  m = in_order(c, s, subjects)
  raw = m.value
  var g = m.state
  var calm_ones = []
  for v in raw
    r = sure(g, v)
    x = r.value
    g = r.state
    calm_ones = calm_ones + [x]
  var vs = []
  for v in calm_ones
    if v.kind is KDyn
      // Pomocniki pytają o wartość w pamięci.
      r = mem(g, v)
      here = r.value
      g = r.state
      vs = vs + [(v with at: AtMemory(at: here))]
    else
      vs = vs + [v]
  // Tekst porównywany z kilkoma stałymi czytamy raz: numer pierwszego z dwóch rejestrów albo −1.
  var read = []
  for v in vs
    if v.kind is KText && match_stmt_words(arms, len(read)) > 1
      r = mem(g, v)
      here = r.value
      g = r.state
      read = read + [next_reg(g)]
      g = int_ins(g, Load(size: SizeX, d: next_reg(g), at: here))
      g = int_ins(g, Load(size: SizeX, d: next_reg(g), at: past(here, 8)))
    else
      read = read + [-1]
  // Każda gałąź zaczyna z tematami i sama je zwalnia.
  held = g.gen.kept
  for v in vs
    if v.tok != 0
      g = let_go(g, v.tok)
  first = next_label(g)
  end = first + len(arms) + 1
  g = jmp(labels(g, len(arms) + 2), first)
  var w = ways_of(g, end)
  id = at(subjects, 0).id
  var i = 0
  for a in arms
    g = restore(start(way_begin(g, w), first + i), held)
    g = match_stmt_arm(c, g, a, vs, read, first + i + 1, id, i)
    w = way_done(g, w)
    g = way_end(g, w)
    i = i + 1
  g = match_stmt_none(c, restore(start(way_begin(g, w), first + i), held), vs, line)
  w = way_done(g, w)
  g = way_end(g, w)
  return start(ways_end(g, w), end)

// Ile gałęzi ma na miejscu j krótki tekst.
fn match_stmt_words(arms: List<Arm>, j: Int) -> Int
  var n = 0
  for a in arms
    if j < len(a.patterns)
      match at(a.patterns, j)
        TextPattern t =>
          if len(words(t.text)) > 0
            n = n + 1
        _ => _ = j
  return n

fn match_stmt_arm(c: Ctx, s: Low, a: Arm, vs: List<Val>, read: List<Int>, next: Int, id: Int, arm: Int) -> Low
  all = len(a.patterns) == 1 && at(a.patterns, 0) is AnyPattern
  var g = s
  var j = 0
  for v in vs
    if not all && j < len(a.patterns)
      g = match_stmt_test(c, g, at(a.patterns, j), v, at(read, j), next)
    j = j + 1
  g = open_scope(g)
  j = 0
  var n = 0
  for v in vs
    if not all && j < len(a.patterns)
      m = bind_pattern(c, g, at(a.patterns, j), v, id, arm, n)
      n = m.value
      g = m.state
    else
      g = done(g, v)
    j = j + 1
  return close_scope(stmts(c, g, a.body))

fn match_stmt_test(c: Ctx, s: Low, p: Pattern, v: Val, first: Int, no: Int) -> Low
  match p
    TextPattern t =>
      w = words(t.text)
      if first >= 0 && len(w) > 0
        ok = next_label(s)
        g = start(br(labels(s, 1), CcEq, first, at(w, 0), ok, no), ok)
        same = next_label(g)
        return start(br(labels(g, 1), CcEq, first + 1, at(w, 1), same, no), same)
      return test_pattern(c, s, p, (v with tok: 0), no)
    _ => return test_pattern(c, s, p, (v with tok: 0), no)

// Żadna gałąź nie pasuje.
fn match_stmt_none(c: Ctx, s: Low, vs: List<Val>, line: Int) -> Low
  t = desc_text(s, new_desc(), s.file)
  d = add_words(t.value, [line, len(vs)])
  o = put_desc(t.state, d)
  offset = o.value
  m = array(c, o.state, vs)
  p = m.value
  g = call_r(c, m.state, "v_nomatch", [Imm(value: offset), p])
  return fail(g, last_reg(g))

// flow.rs:438 (test)
fn test_pattern(c: Ctx, s: Low, p: Pattern, v: Val, no: Int) -> Low
  match p
    AnyPattern => return s
    BindPattern => return s
    TextPattern t =>
      ok = next_label(s)
      m = is_text(c, labels(s, 1), v, t.text)
      x = m.value
      return start(jump(m.state, x, ok, no), ok)
    ListPattern l =>
      m = as_list(c, s, v, no)
      match m.value
        NoVal => return m.state
        Val list => return test_pattern_items(c, m.state, l.items, list, no)
    NamePattern x =>
      if names.is_type(c.env, x.name) || not (names.find_variant(c.env, x.name) is NoKey)
        return fits_type(c, s, name_type(x.name), v, no, false)
      return s

fn test_pattern_items(c: Ctx, s: Low, items: List<Pattern>, l: Val, no: Int) -> Low
  o = opnd(l)
  r = reg_of(s, o)
  var g = list_len(reg(s, o), r)
  n = last_reg(g)
  ok = next_label(g)
  g = start(br(labels(g, 1), CcEq, n, Imm(value: len(items)), ok, no), ok)
  var i = 0
  for p in items
    if not (p is AnyPattern || p is BindPattern)
      m = item_of(g, l, i)
      x = m.value
      g = test_pattern(c, m.state, p, x, no)
    i = i + 1
  return g

// flow.rs:469
fn name_type(name: String) -> PlacedType
  return placed(names.named(name), "n" + name)

// Lista pod wartością. NoVal: ta wartość nigdy nie jest listą.
// flow.rs:478
fn as_list(c: Ctx, s: Low, v: Val, no: Int) -> MadeMaybeVal
  if is_list(v.kind)
    return MadeMaybeVal(state: s, value: v)
  if v.kind is KDyn
    m = mem(s, v)
    here = m.value
    tag = next_reg(m.state)
    var g = int_ins(m.state, Load(size: SizeB, d: tag, at: here))
    ok = next_label(g)
    g = start(br(labels(g, 1), CcEq, tag, Imm(value: 9), ok, no), ok)
    x = load(g, past(here, 8), list_kind(g.kinds, KDyn))
    list = x.value
    return MadeMaybeVal(state: x.state, value: list)
  arms = arms_of(s.kinds, v.kind)
  i = as_list_arm(arms)
  if i < 0
    return MadeMaybeVal(state: jmp(s, no), value: NoVal)
  arm = at(arms, i)
  o = opnd(v)
  p = reg_of(s, o)
  var h = arm_of(reg(s, o), p)
  r = last_reg(h)
  m = arm_rep(c, h, arm)
  number = m.value
  ok = next_label(m.state)
  h = start(br(labels(m.state, 1), CcEq, r, Imm(value: number), ok, no), ok)
  y = inside(h, p, arm)
  x = y.value
  return as_list(c, y.state, x, no)

// Który człon unii jest listą, a gdy żaden, to który jest wartością Dyn. −1: nie ma takiego.
fn as_list_arm(arms: List<Kind>) -> Int
  var i = 0
  for a in arms
    if is_list(a)
      return i
    i = i + 1
  i = 0
  for a in arms
    if a is KDyn
      return i
    i = i + 1
  return -1

// flow.rs:510 (item)
fn item_of(s: Low, l: Val, i: Int) -> MadeVal
  k = item_kind(l.kind)
  o = opnd(l)
  r = reg_of(s, o)
  g = items_at(reg(s, o), r)
  return load(g, RegAt(reg: last_reg(g), offset: i * step_of(k)), k)

// Zmienne wzorca, który już pasuje. Zabiera wartość. n: numer pierwszej zmiennej do `pattern_key`, wynik: następny.
// flow.rs:517 (bind)
fn bind_pattern(c: Ctx, s: Low, p: Pattern, v: Val, id: Int, arm: Int, n: Int) -> MadeInt
  match p
    BindPattern b => return MadeInt(state: declare(c, s, b.name, pattern_key(id, arm, n), v), value: n + 1)
    NamePattern x =>
      match x.bind
        NoName => return MadeInt(state: done(s, v), value: n)
        Named b =>
          m = bind_pattern_as(c, s, x.name, v)
          y = m.value
          return MadeInt(state: declare(c, m.state, b.name, pattern_key(id, arm, n), y), value: n + 1)
    ListPattern l =>
      if not binds(p)
        return MadeInt(state: done(s, v), value: n)
      m = bind_pattern_items(c, s, l.items, (v with tok: 0), id, arm, n)
      next = m.value
      return MadeInt(state: done(m.state, v), value: next)
    _ => return MadeInt(state: done(s, v), value: n)

// Wartość z rodzajem, który podaje wzorzec.
fn bind_pattern_as(c: Ctx, s: Low, name: String, v: Val) -> MadeVal
  if v.kind is KDyn && names.is_type(c.env, name)
    m = kind_of(c, s, name_type(name).shape)
    k = m.value
    return coerce(c, m.state, v, k)
  if is_union(v.kind)
    m = kind_of(c, s, name_type(name).shape)
    k = m.value
    return narrow(c, m.state, v, k)
  return MadeVal(state: s, value: v)

fn bind_pattern_items(c: Ctx, s: Low, items: List<Pattern>, v: Val, id: Int, arm: Int, n: Int) -> MadeInt
  never = next_label(s)
  m = bind_pattern_list(c, labels(s, 1), v, never)
  var next = n
  match m.value
    NoVal => return MadeInt(state: m.state, value: next)
    Val l =>
      var g = m.state
      var i = 0
      for p in items
        if binds(p)
          o = item_of(g, l, i)
          x = o.value
          b = bind_pattern(c, o.state, p, x, id, arm, next)
          next = b.value
          g = b.state
        i = i + 1
      return MadeInt(state: g, value: next)

// Lista pod wartością, o której wiadomo, że nią jest.
fn bind_pattern_list(c: Ctx, s: Low, v: Val, never: Int) -> MadeMaybeVal
  var g = s
  var lent = v
  if is_union(v.kind)
    o = opnd(v)
    p = reg_of(g, o)
    arms = arms_of(g.kinds, v.kind)
    i = as_list_arm(arms)
    var k = KDyn as Kind
    if i >= 0
      k = at(arms, i)
    m = inside(reg(g, o), p, k)
    lent = m.value
    g = m.state
  if not (lent.kind is KDyn)
    return as_list(c, g, lent, never)
  dyns = list_kind(g.kinds, KDyn)
  m = mem(g, lent)
  here = m.value
  x = load(m.state, past(here, 8), dyns)
  list = x.value
  return MadeMaybeVal(state: x.state, value: list)

// flow.rs:566
fn binds(p: Pattern) -> Bool
  match p
    BindPattern => return true
    NamePattern n => return n.bind is Named
    ListPattern l =>
      for x in l.items
        if binds(x)
          return true
      return false
    _ => return false
