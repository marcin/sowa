// lower.rs:1735
fn lend(c: Ctx, s: Low) -> MadeSigs
  asks = c.sigs.map(x => sig_asks(c, x, s.moved))
  var lent = c.sigs.map(x => x.params.map(_k => true))
  var changed = true
  while changed
    next = lent_again(asks, lent)
    changed = next != lent
    lent = next
  var known = s.moved
  var sigs = []
  var i = 0
  for x in c.sigs
    flags = at(lent, i)
    sigs = sigs + [x with lent: flags]
    var n = 0
    for p in x.decl.params
      if at(flags, n)
        known = moves.keep_one(x.body, p.name, known)
      n = n + 1
    i = i + 1
  return MadeSigs(state: (s with moved: known), value: sigs)

// Parametr może być pożyczony, gdy pożyczają go wszystkie te miejsca.
fn sig_asks(c: Ctx, x: Sig, known: moves.Moves) -> List<Ask>
  set = moves.assigned(x.body)
  var out = []
  var i = 0
  for p in x.decl.params
    if has_key(set, p.name) || moves.split_kept(x.body, p.name, known)
      out = out + [NeverLent]
    else
      out = out + [param_ask(c, moves.lent_to(x.body, p.name, known), at(x.params, i))]
    i = i + 1
  return out

fn param_ask(c: Ctx, to: moves.MaybeLent, k: Kind) -> Ask
  match to
    moves.Kept => return NeverLent
    moves.Lent l =>
      var out = []
      for a in l.args
        match lent_place(c, a, k)
          LentPlace p => out = out + [p]
          NeverLent => return NeverLent
      return LentTo(places: out)

fn lent_place(c: Ctx, a: moves.LentArg, k: Kind) -> LentPlace | NeverLent
  match get(c.sig_ids, a.call)
    NoKey => return NeverLent
    Int fn_at =>
      f = at(c.sigs, fn_at)
      i = param_index(f, a.args, a.index)
      if i < 0 || i >= len(f.params)
        return NeverLent
      if at(f.params, i) != k
        return NeverLent
      return LentPlace(sig: fn_at, param: i)

fn param_index(f: Sig, args: List<Arg>, index: Int) -> Int
  match at(args, index).name
    Named n =>
      var i = 0
      for p in f.decl.params
        if p.name == n.name
          return i
        i = i + 1
      return -1
    NoName =>
      var before = 0
      var i = 0
      while i < index
        if at(args, i).name is NoName
          before = before + 1
        i = i + 1
      return before

fn lent_again(asks: List<List<Ask>>, lent: List<List<Bool>>) -> List<List<Bool>>
  return asks.map(xs => xs.map(a => ask_holds(a, lent)))

fn ask_holds(a: Ask, lent: List<List<Bool>>) -> Bool
  match a
    LentTo t =>
      for p in t.places
        if not at(at(lent, p.sig), p.param)
          return false
      return true
    _ => return false

// lower.rs:1777
fn program(env: names.Env, helpers: List<String>) -> Setup
  var s = new_low(empty_map())
  var c = Ctx(env: env, sig_ids: empty_map(), sigs: [], helps: help_ids(helpers))
  for f in env.fn_list
    match f.body
      Body b =>
        s = s with moved: moves.body_moves(b.steps, s.moved)
        m = new_sig(c, s, f.decl, b.steps, code_file(f))
        sig = m.value
        s = m.state
        number = len(c.sigs)
        c = c with sig_ids: put(c.sig_ids, f.decl.name, number), sigs: c.sigs + [sig]
      NoBody => _ = f
  l = lend(c, s)
  sigs = l.value
  return Setup(state: l.state, ctx: (c with sigs: sigs))

// Plik z kodem funkcji: ten z impl/, gdy jest.
fn code_file(f: names.FnEntry) -> String
  match f.imp
    names.FnSource i => return i.file.path
    names.NoFn => return f.file.path

fn help_ids(list: List<String>) -> Map<String, Int>
  var out = empty_map()
  var i = 0
  for x in list
    out = put(out, x, i)
    i = i + 1
  return out

fn new_sig(c: Ctx, s: Low, d: FnDecl, steps: List<Stmt>, file: String) -> MadeSig
  id = s.func_count
  var g = s with func_count: id + 2
  var params = []
  for p in d.params
    m = kind_of(c, g, p.shape)
    k = m.value
    g = m.state
    params = params + [k]
  var out = KDyn as Kind
  match d.result
    NoType => _ = id
    TypeExpr shape =>
      if facts.always_returns(steps)
        m = kind_of(c, g, shape)
        out = m.value
        g = m.state
  return MadeSig(state: g, value: Sig(id: id, any: id + 1, decl: d, body: steps, file: file, params: params, lent: [], ret: out))

fn sig_of(c: Ctx, name: String) -> MaybeSig
  match get(c.sig_ids, name)
    Int i => return at(c.sigs, i)
    NoKey => return NoSig

// lower.rs:1798
fn fix(c: Ctx, s: Low, j: Job) -> MadeDescs
  var g = s with tys: empty_map(), guessed: false
  var dyns = -1
  while true
    funcs = g.func_count
    types = g.type_count
    m = try_job(c, (g with again: false), j)
    out = m.value
    g = m.state
    if not g.again
      // KDyn mógł się wziąć z próby, która nie znała jeszcze rodzaju elementów listy, a potem już zostaje.
      // Dlatego takie zmienne ustala się od nowa, dopóki ubywa KDyn.
      n = len(dyn_keys(g))
      if not g.guessed || n == 0 || dyns >= 0 && n >= dyns
        return MadeDescs(state: g, value: out)
      dyns = n
      for key in dyn_keys(g)
        g = g with tys: drop_key(g.tys, key)
    if g.type_count > types
      g = g with ty_ids: kept_ids(g.ty_ids, types)
    g = g with func_count: funcs, type_count: types
  return MadeDescs(state: g, value: [])

fn dyn_keys(s: Low) -> List<Int>
  return keys(s.tys).filter(key => has_kind(s.kinds, get(s.tys, key) as Kind or KNever, KDyn))

fn kept_ids(ids: Map<String, Int>, below: Int) -> Map<String, Int>
  var out = ids
  for place in keys(ids)
    match get(ids, place)
      Int i =>
        if i >= below
          out = drop_key(out, place)
      NoKey => _ = place
  return out

fn try_job(c: Ctx, s: Low, j: Job) -> MadeDescs
  g = open_scope(s with scopes: no_scopes())
  match j
    FunJob x => return MadeDescs(state: function(c, (g with gen: new_gen(x.name)), x.name), value: [])
    AnyJob x => return MadeDescs(state: function_any(c, (g with gen: new_gen(x.name)), x.name), value: [])
    EntryJob x => return MadeDescs(state: entry_body(c, (g with gen: new_gen(x.name)), x.name, x.given), value: [])
    TypeJob x => return def(c, g, x.name, x.body)

// lower.rs:1822
fn abi(out: Kind, params: List<Kind>) -> Abi
  floats = len(params.filter(k => k is KFloat))
  var i = 0
  if is_wide(out)
    i = 1
  var cap = 8
  if i + len(params) - floats > 8 || floats > 8
    cap = 7
  var f = 0
  var more = 0
  var places = []
  for k in params
    if k is KFloat && f < 8
      f = f + 1
      places = places + [-1]
    else if k is not KFloat && i < cap
      i = i + 1
      places = places + [-1]
    else
      places = places + [more]
      more = more + 8
  return Abi(places: places, more: more)

fn slot_size(k: Kind) -> Size
  if k is KFloat
    return SizeD
  return SizeX

// Rejestry parametrów na wejściu do funkcji.
// lower.rs:1843
fn enter(s: Low, out: Kind, params: List<Kind>) -> MadeEnter
  a = abi(out, params)
  first = next_reg(s)
  var g = s
  var to = AtMemory(at: RegAt(reg: first, offset: 0)) as At
  if is_wide(out)
    g = add_param(new_int(g), first)
  else
    m = fresh(g, out)
    to = m.value
    g = m.state
  var regs = []
  var i = 0
  for k in params
    r = next_reg(g)
    if k is KFloat
      g = new_float(g)
    else
      g = new_int(g)
    if at(a.places, i) < 0
      g = add_param(g, r)
    regs = regs + [r]
    i = i + 1
  if a.more > 0
    p = next_reg(g)
    g = add_param(new_int(g), p)
    i = 0
    for k in params
      if at(a.places, i) >= 0
        g = ins(g, Load(size: slot_size(k), d: at(regs, i), at: RegAt(reg: p, offset: at(a.places, i))))
      i = i + 1
  var ats = []
  i = 0
  for k in params
    ats = ats + [param_at(k, at(regs, i))]
    i = i + 1
  return MadeEnter(state: g, out: to, params: ats)

fn param_at(k: Kind, r: Int) -> At
  if k is KFloat
    return AtFloat(reg: r)
  if is_wide(k)
    return AtMemory(at: RegAt(reg: r, offset: 0))
  return AtOperand(value: InReg(reg: r))

fn at_reg(a: At) -> MaybeReg
  match a
    AtFloat f => return Reg(reg: f.reg)
    AtOperand o =>
      match o.value
        InReg r => return Reg(reg: r.reg)
        _ => return NoReg
    _ => return NoReg

// lower.rs:1885 (job)
fn run_job(c: Ctx, s: Low, j: Job) -> Low
  var name = ""
  var any = false
  match j
    FunJob x => name = x.name
    AnyJob x =>
      name = x.name
      any = true
    _ => return bug(s, "job bez funkcji programu")
  match sig_of(c, name)
    NoSig => return bug(s, "nie ma funkcji " + name)
    Sig x =>
      var id = x.id
      if any
        id = x.any
      return keep_gen(fix(c, (s with file: x.file), j).state, id)

fn keep_gen(s: Low, id: Int) -> Low
  f = gen_func(s.gen)
  return keep_func((s with gen: new_gen("")), id, f)

// Funkcja z argumentami Dyn: sprawdza ich typy i woła właściwą.
// lower.rs:1903
fn function_any(c: Ctx, s: Low, name: String) -> Low
  match sig_of(c, name)
    NoSig => return bug(s, "nie ma funkcji " + name)
    Sig x =>
      e = enter(s, x.ret, x.params.map(_k => KDyn))
      out = e.out
      ats = e.params
      var g = e.state
      var i = 0
      for p in x.decl.params
        g = add_var(c, g, p.name, 0 - i - 1, KDyn, at(ats, i))
        i = i + 1
      all = scope_vars(g)
      g = g with scopes: scopes_of([])
      var vs = []
      var known = []
      i = 0
      for p in x.decl.params
        w = wh(g, name + ": parametr " + p.name)
        place = w.value
        var_ = at(all, i)
        g = w.state with scopes: scopes_of(known + [var_])
        t = take_var(c, g, i)
        raw = t.value
        m = conform(c, t.state, raw, placed(p.shape, "p" + to_string(x.id) + "." + to_string(i)), place, at(x.params, i))
        v = m.value
        g = m.state
        // Następne typy czytają już sprawdzoną wartość.
        known = known + [var_ with kind: v.kind, at: v.at, tok: 0]
        g = g with scopes: scopes_of(known)
        vs = vs + [v]
        i = i + 1
      r = call_sig(c, want(c, g, name, false), x.id, x.ret, x.params, x.lent, vs)
      back = r.value
      o = own(c, r.state, back)
      from = o.value
      return ret(forget_to(put_at(o.state, from, x.ret, out), 0), at_reg(out))

fn scope_vars(s: Low) -> List<Var>
  var out = []
  var i = 0
  while i < s.scopes.count
    out = out + [var_at(s, i)]
    i = i + 1
  return out

// lower.rs:1932
fn call_sig(c: Ctx, s: Low, id: Int, back: Kind, params: List<Kind>, lent: List<Bool>, vs: List<Val>) -> MadeVal
  a = abi(back, params)
  var g = s
  var args = [] as List<Operand>
  var out = AtNone as At
  if is_wide(back)
    g = temp(g, back)
    m = last_place(g)
    o = addr_of(g, m)
    g = addr(g, m)
    args = [o]
    out = AtMemory(at: m)
  // Najpierw przygotowanie, na końcu przekazanie własności: błąd w środku zwolni wszystko.
  var ready = []
  var i = 0
  for v in vs
    r = call_ready(c, g, v, at(params, i), at(lent, i))
    x = r.value
    g = r.state
    ready = ready + [x]
    i = i + 1
  var extra = RegAt(reg: 0, offset: 0) as Memory
  if a.more > 0
    g = temp_place(g, a.more)
    extra = last_place(g)
  var later = []
  i = 0
  for v in ready
    k = at(params, i)
    m = arg_operand(g, v, k)
    o = m.value
    g = m.state
    if at(lent, i)
      later = [v] + later
    else if v.tok != 0
      g = let_go(g, v.tok)
    off = at(a.places, i)
    if off < 0
      args = args + [o]
    else
      g = ins(g, Store(size: slot_size(k), value: o, at: past(extra, off)))
    i = i + 1
  if a.more > 0
    o = addr_of(g, extra)
    g = addr(g, extra)
    args = args + [o]
  r = next_reg(g)
  var result = NoReg as MaybeReg
  if not is_wide(back)
    result = Reg(reg: r)
    out = param_at(back, r)
    if back is KFloat
      g = new_float(g)
    else
      g = new_int(g)
  clean = clean_id(g)
  g = ins(risk(g), CallFn(target: FnTarget(id: id), args: args, result: result, clean: CleanAt(id: clean)))
  w = owned(c, g, back, out)
  v = w.value
  g = w.state
  for x in later
    g = done(g, x)
  return MadeVal(state: g, value: v)

fn call_ready(c: Ctx, s: Low, v: Val, k: Kind, lent: Bool) -> MadeVal
  m = coerce(c, s, v, k)
  x = m.value
  w = sure(m.state, x)
  if lent || is_scalar(k)
    return w
  y = w.value
  return own_val(c, w.state, y)

fn arg_operand(s: Low, v: Val, k: Kind) -> MadeOperand
  match v.at
    AtFloat f => return MadeOperand(state: s, value: InReg(reg: f.reg))
    _ => _ = k
  if is_wide(k)
    m = mem(s, v)
    from = m.value
    o = addr_of(m.state, from)
    return MadeOperand(state: addr(m.state, from), value: o)
  match v.at
    AtOperand o => return MadeOperand(state: s, value: o.value)
    _ => return MadeOperand(state: s, value: Imm(value: 0))

// lower.rs:2003
fn function(c: Ctx, s: Low, name: String) -> Low
  match sig_of(c, name)
    NoSig => return bug(s, "nie ma funkcji " + name)
    Sig x =>
      e = enter(s, x.ret, x.params)
      out = e.out
      ats = e.params
      p = check_params(c, function_vars(c, e.state, x, ats), x)
      // Wartości, które żyją do końca funkcji, także przy sprawdzaniu wyniku.
      low = p.toks
      k = seen_params(c, p.state, x)
      seen = k.value
      return function_body(c, k.state, x, out, low, seen)

fn function_vars(c: Ctx, s: Low, x: Sig, ats: List<At>) -> Low
  var g = s
  var i = 0
  for p in x.decl.params
    k = at(x.params, i)
    key = 0 - i - 1
    g = note(g, key, k).state
    if at(x.lent, i)
      g = borrow_var(g, p.name, key, k, at(ats, i))
    else
      g = add_var(c, g, p.name, key, k, at(ats, i))
    i = i + 1
  return g

fn check_params(c: Ctx, s: Low, x: Sig) -> MadeToks
  var g = s
  var toks = []
  var i = 0
  for p in x.decl.params
    t = placed(p.shape, "p" + to_string(x.id) + "." + to_string(i))
    m = trusted(c, g, t, at(x.params, i))
    known = m.value
    g = m.state
    if not known
      w = wh(g, x.decl.name + ": parametr " + p.name)
      place = w.value
      g = w.state
      // Typ parametru widzi tylko wcześniejsze parametry.
      all = scope_vars(g)
      now = at(all, i)
      g = g with scopes: scopes_of(first_vars(all, i))
      r = check_var(c, g, t, now, place)
      tok = r.value
      g = r.state with scopes: scopes_of(all)
      if tok != 0
        toks = toks + [tok]
    i = i + 1
  return MadeToks(state: g, toks: toks)

fn first_vars(list: List<Var>, n: Int) -> List<Var>
  var out = []
  for v in list
    if len(out) < n
      out = out + [v]
  return out

// Warunek wyniku czyta parametry z wejścia. Kopia jest potrzebna, gdy ciało je zmienia.
fn seen_params(c: Ctx, s: Low, x: Sig) -> MadeVars
  match x.decl.result
    NoType => return MadeVars(state: s, value: [])
    shape =>
      used = moves.type_names(shape)
      var g = s
      var seen = []
      var i = 0
      for p in x.decl.params
        if has_key(used, p.name)
          v = var_at(g, i)
          if at(x.lent, i)
            seen = seen + [v]
          else
            m = copy_param(c, g, v, i)
            to = m.value
            g = m.state
            seen = seen + [to]
        i = i + 1
      return MadeVars(state: g, value: seen)

fn copy_param(c: Ctx, s: Low, v: Var, i: Int) -> MadeVar
  x = read_var(s, i)
  o = own(c, s, x)
  from = o.value
  f = fresh(o.state, v.kind)
  to = f.value
  g = add_var(c, open_scope(put_at(f.state, from, v.kind, to)), v.name, v.key, v.kind, to)
  out = var_at(g, g.scopes.count - 1)
  return MadeVar(state: forget_scope(g), value: out)

fn function_body(c: Ctx, s: Low, x: Sig, out: At, low: List<Int>, seen: List<Var>) -> Low
  exit = next_label(s)
  var g = labels(s, 1)
  var check = NoCheck as MaybeCheck
  match x.decl.result
    NoType => _ = exit
    TypeExpr shape =>
      w = wh(g, x.decl.name + ": wynik")
      place = w.value
      g = w.state
      check = CheckType(shape: placed(shape, "r" + to_string(x.id)), wh: place)
  var keep = low
  for v in seen
    if v.tok != 0
      keep = keep + [v.tok]
  for tok in keep
    g = to_bottom(g, tok)
  g = g with ret: RetTo(kind: x.ret, at: out, exit: exit, keep: len(keep), check: check, seen: seen, got: KNever, key: 0)
  for id in moves.ref_lets(x.body, g.moved)
    g = g with views: put(g.views, id, true)
  end = next_label(g)
  g = stmts(c, open_scope(labels(g, 1)), x.body)
  if is_open(g)
    // Unit bez sprawdzania typu.
    g = return_value(c, (g with ret: (g.ret with check: NoCheck, exit: end)), unit_val())
  g = close_scope(g)
  var i = g.scopes.count
  while i > 0
    i = i - 1
    tok = var_at(g, i).tok
    if tok != 0
      g = let_go(g, tok)
  g = start(g, exit)
  match check
    NoCheck => _ = exit
    CheckType t =>
      if is_open(g)
        m = trusted(c, g, t.shape, x.ret)
        known = m.value
        g = m.state
        if not known
          g = check_at(c, (g with scopes: scopes_of(seen)), t.shape, x.ret, out, t.wh)
  g = start(jmp(g, end), end)
  return forget_to(ret(drop_down_to((g with scopes: no_scopes()), 0, empty_map()), at_reg(out)), 0)

// lower.rs:2069
fn check_at(c: Ctx, s: Low, t: PlacedType, k: Kind, a: At, wh: Int) -> Low
  ok = next_label(s)
  var g = quick(c, labels(s, 1), t, k, a, ok)
  if is_open(g)
    w = owned(c, g, k, a)
    v = w.value
    m = conform(c, w.state, v, t, wh, k)
    x = m.value
    o = own(c, m.state, x)
    from = o.value
    g = jmp(put_at(o.state, from, k, a), ok)
  return start(g, ok)

// Sprawdza parametr. Sprawdzenie może zamienić Int na Money albo Float. Wynik: numer trzymanej wartości albo 0.
// lower.rs:2082
fn check_var(c: Ctx, s: Low, t: PlacedType, v: Var, wh: Int) -> MadeInt
  k = v.kind
  var g = s
  var mine = AtNone as At
  var tok = 0
  if v.tok == 0 && not is_scalar(k)
    // Pożyczony parametr: nowa wartość potrzebuje własnego miejsca.
    f = fresh(g, k)
    mine = f.value
    r = rep(c, zero(f.state, mine, k), k)
    number = r.value
    g = hold(r.state, held_at(mine), number)
    tok = last_tok(g)
  ok = next_label(g)
  g = quick(c, labels(g, 1), t, k, v.at, ok)
  if is_open(g)
    m = conform(c, g, new_val(k, v.at, 0), t, wh, k)
    x = m.value
    o = own(c, m.state, x)
    from = o.value
    g = jmp(checked_to(c, o.state, v, from, mine), ok)
  return MadeInt(state: start(g, ok), value: tok)

fn checked_to(c: Ctx, s: Low, v: Var, from: At, mine: At) -> Low
  k = v.kind
  match mine, v.at
    AtNone, _ =>
      var g = s
      if v.tok != 0
        r = rep(c, g, k)
        number = r.value
        g = drop_what(r.state, held_at(v.at), number)
      return put_at(g, from, k, v.at)
    AtMemory m, AtMemory to =>
      match to.at
        RegAt p => return ins(put_at(s, from, k, mine), AddressOf(d: p.reg, at: m.at))
        _ => return put_at(put_at(s, from, k, mine), mine, k, v.at)
    _, _ => return put_at(put_at(s, from, k, mine), mine, k, v.at)
