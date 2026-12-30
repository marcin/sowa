// lower.rs:1207
fn note(s: Low, key: Int, k: Kind) -> MadeKind
  match get(s.tys, key)
    NoKey => return MadeKind(state: (s with tys: put(s.tys, key, k)), value: k)
    Kind old =>
      j = join_kinds(s, old, k)
      both = j.value
      g = j.state
      if both == old
        return MadeKind(state: g, value: both)
      guess = g.guessed || has_kind(g.kinds, old, KNever)
      return MadeKind(state: (g with guessed: guess, tys: put(g.tys, key, both), again: true), value: both)

// lower.rs:1224
fn find(s: Low, name: String) -> Int
  return last_named(s.scopes.last, name)

fn last_named(last: Map<String, Int>, name: String) -> Int
  match get(last, name)
    Int i => return i
    NoKey => return -1

// lower.rs:1233
fn declare(c: Ctx, s: Low, name: String, key: Int, v: Val) -> Low
  n = note(s, key, v.kind)
  k = n.value
  ranged = v.kind is KInt && k is KInt
  x = coerce(c, n.state, v, k)
  w = x.value
  o = own(c, x.state, w)
  from = o.value
  f = fresh(o.state, k)
  to = f.value
  g = put_at(f.state, from, k, to)
  return add_range(c, g, name, key, k, to, ranged, v.lo, v.hi)

// lower.rs:1242
fn fresh(s: Low, k: Kind) -> MadeAt
  if k is KFloat
    r = next_reg(s)
    return MadeAt(state: new_float(s), value: AtFloat(reg: r))
  if is_wide(k)
    g = place(s, size_of(k))
    m = last_place(g)
    return MadeAt(state: g, value: AtMemory(at: m))
  r = next_reg(s)
  return MadeAt(state: new_int(s), value: AtOperand(value: InReg(reg: r)))

// lower.rs:1249
fn add_var(c: Ctx, s: Low, name: String, key: Int, k: Kind, a: At) -> Low
  return add_range(c, s, name, key, k, a, false, 0, 0)

fn add_range(c: Ctx, s: Low, name: String, key: Int, k: Kind, a: At, ranged: Bool, lo: Int, hi: Int) -> Low
  if is_scalar(k)
    return s with scopes: push_var(s.scopes, Var(name: name, key: key, kind: k, at: a, tok: 0, ranged: ranged, lo: lo, hi: hi))
  m = rep(c, s, k)
  id = m.value
  g = hold(m.state, held_at(a), id)
  tok = last_tok(g)
  return g with scopes: push_var(g.scopes, Var(name: name, key: key, kind: k, at: a, tok: tok, ranged: ranged, lo: lo, hi: hi))

fn borrow_var(s: Low, name: String, key: Int, k: Kind, a: At) -> Low
  return s with scopes: push_var(s.scopes, Var(name: name, key: key, kind: k, at: a, tok: 0, ranged: false, lo: 0, hi: 0))

fn scopes_of(vars: List<Var>) -> Scopes
  var u = no_scopes()
  for v in vars
    u = push_var(u, v)
  return u

fn push_var(u: Scopes, v: Var) -> Scopes
  n = u.count
  before = last_named(u.last, v.name)
  return u with names: put(u.names, v.name, true), names_at: put(u.names_at, n, v.name), last: put(u.last, v.name, n), hidden: put(u.hidden, n, before), vars: put(u.vars, n, v), count: n + 1

fn set_var(u: Scopes, i: Int, v: Var) -> Scopes
  return u with vars: put(u.vars, i, v), empty: drop_key(u.empty, v.tok)

fn var_at(s: Low, i: Int) -> Var
  match get(s.scopes.vars, i)
    NoKey => return Var(name: "", key: 0, kind: KDyn, at: AtNone, tok: 0, ranged: false, lo: 0, hi: 0)
    v => return v

fn is_empty(s: Low, i: Int) -> Bool
  return has_key(s.scopes.empty, var_at(s, i).tok)

// lower.rs:1258 (put)
fn put_at(s: Low, from: At, k: Kind, to: At) -> Low
  match to, from
    AtMemory m, _ => return store(s, from, k, m.at)
    AtFloat d, AtFloat r => return ins(s, Move(d: d.reg, from: r.reg))
    AtOperand d, AtOperand r => return put_reg(s, d.value, r.value)
    AtOperand d, AtNone => return put_reg(s, d.value, Imm(value: 0))
    _, _ => return bug(s, "zapis w innym rodzaju miejsca")

fn put_reg(s: Low, to: Operand, from: Operand) -> Low
  match to, from
    InReg d, InReg r => return ins(s, Move(d: d.reg, from: r.reg))
    InReg d, Imm n => return ins(s, LoadInt(d: d.reg, value: n.value))
    InReg d, WideImm n => return ins(s, LoadWide(d: d.reg, high: n.high, low: n.low))
    _, _ => return bug(s, "zapis do liczby")

// lower.rs:1269
fn assign(c: Ctx, s: Low, i: Int, v: Val) -> Low
  x = var_at(s, i)
  n = note(s, x.key, v.kind)
  k = n.value
  // Typ zmiennej się zmienił: ta wersja kodu i tak zostanie wyrzucona.
  if k != x.kind
    return done(n.state, v)
  m = coerce(c, n.state, v, k)
  w = m.value
  o = own(c, m.state, w)
  from = o.value
  var g = o.state
  if x.tok != 0 && not is_empty(g, i)
    r = rep(c, g, k)
    id = r.value
    g = drop_what(r.state, held_at(x.at), id)
  g = put_at(g, from, k, x.at)
  return g with scopes: set_var(g.scopes, i, (x with ranged: false))

// lower.rs:1289
fn read_var(s: Low, i: Int) -> Val
  v = var_at(s, i)
  r = new_val(v.kind, v.at, 0)
  if v.ranged
    return within(r, v.lo, v.hi)
  return r

// lower.rs:1298
fn take_var(c: Ctx, s: Low, i: Int) -> MadeVal
  v = var_at(s, i)
  if v.tok == 0
    r = read_var(s, i)
    return MadeVal(state: s, value: r)
  var g = s
  var to = v.at
  match v.at
    AtMemory m =>
      g = temp(g, v.kind)
      p = last_place(g)
      g = copy(g, p, m.at, size_of(v.kind))
      to = AtMemory(at: p)
    AtOperand =>
      d = next_reg(g)
      g = int_ins(g, Move(d: d, from: held_reg(v.at)))
      to = AtOperand(value: InReg(reg: d))
    _ => _ = v
  g = zero(g, v.at, v.kind)
  return owned(c, (g with scopes: set_empty(g.scopes, v.tok)), v.kind, to)

fn held_reg(a: At) -> Int
  match held_at(a)
    HeldReg h => return h.reg
    HeldMemory => return -1

fn set_empty(u: Scopes, tok: Int) -> Scopes
  return u with empty: put(u.empty, tok, true)

fn set_full(u: Scopes, tok: Int) -> Scopes
  return u with empty: drop_key(u.empty, tok)

// lower.rs:1321
fn open_scope(s: Low) -> Low
  return s with scopes: push_scope(s.scopes)

fn push_scope(u: Scopes) -> Scopes
  return u with starts: u.starts + [u.count]

// lower.rs:1324
fn close_scope(s: Low) -> Low
  from = at(s.scopes.starts, len(s.scopes.starts) - 1)
  n = s.scopes.count
  var g = s with scopes: pop_scope(s.scopes, from)
  var i = n - 1
  while i >= from
    v = var_at(g, i)
    if v.tok != 0
      if is_empty(g, i)
        g = let_go(g, v.tok)
        g = g with scopes: set_full(g.scopes, v.tok)
      else
        g = drop_tok(g, v.tok)
    match v.at
      AtMemory m => g = give(g, m.at)
      _ => _ = v
    i = i - 1
  return g

fn forget_scope(s: Low) -> Low
  from = at(s.scopes.starts, len(s.scopes.starts) - 1)
  return s with scopes: pop_scope(s.scopes, from)

fn pop_scope(u: Scopes, from: Int) -> Scopes
  n = len(u.starts) - 1
  var starts = []
  var i = 0
  while i < n
    starts = starts + [at(u.starts, i)]
    i = i + 1
  var out = u with starts: starts
  while out.count > from
    out = pop_var(out)
  return out

fn pop_var(u: Scopes) -> Scopes
  i = u.count - 1
  name = get(u.names_at, i) as String or ""
  before = get(u.hidden, i) as Int or -1
  if before < 0
    return u with names: drop_key(u.names, name), last: put(u.last, name, before), count: i
  return u with last: put(u.last, name, before), count: i

// lower.rs:1334
fn empties(s: Low) -> Toks
  return s.scopes.empty

// lower.rs:1337
fn set_empties(s: Low, e: Toks) -> Low
  return s with scopes: with_empties(s.scopes, e)

fn with_empties(u: Scopes, e: Toks) -> Scopes
  return u with empty: e

fn both_empty(a: Toks, b: Toks) -> Toks
  var out = a
  for t in keys(a)
    if not has_key(b, t)
      out = drop_key(out, t)
  return out

// lower.rs:1345 (ways)
fn ways_of(s: Low, end: Int) -> Ways
  return Ways(from: empties(s), held: held_count(s), all: empty_map(), none: true, end: end)

fn way_begin(s: Low, w: Ways) -> Low
  return set_empties(s, w.from)

fn way_done(s: Low, w: Ways) -> Ways
  if not is_open(s)
    return w
  now = empties(s)
  if w.none
    return w with all: now, none: false
  return w with all: both_empty(w.all, now)

fn way_end(s: Low, w: Ways) -> Low
  if held_count(s) != w.held
    return bug(s, "droga zostawia inne wartości")
  return jmp(s, w.end)

fn ways_end(s: Low, w: Ways) -> Low
  if w.none
    return set_empties(s, w.from)
  return set_empties(s, w.all)

// lower.rs:1364 (aside)
fn aside_of(s: Low) -> Aside
  return Aside(empties: empties(s), kept: s.gen.kept)

fn aside_end(s: Low, a: Aside) -> Low
  return set_empties(restore(s, a.kept), a.empties)

// lower.rs:1372
fn before_loop(s: Low, body: List<Stmt>) -> Low
  set = moves.assigned(body)
  var g = s
  var i = 0
  while i < g.scopes.count
    v = var_at(g, i)
    if has_key(set, v.name)
      g = g with scopes: set_var(g.scopes, i, (v with ranged: false))
    i = i + 1
  return g
