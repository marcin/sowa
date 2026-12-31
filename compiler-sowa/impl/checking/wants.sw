// W zwykłym przebiegu want ma co robić tylko wtedy, gdy jest co zdjąć z mixes.
fn is_idle(s: State) -> Bool
  return not s.literals.active && len(s.mixes) == 0

fn want(s: State, e: Expr, shape: TypeExpr) -> State
  if is_idle(s)
    return s
  shapes = flat(s.env, shape)
  var out = s
  if len(out.mixes) > 0 && len(shapes.filter(x => takes_both(out.env, x))) > 0
    out = out with mixes: out.mixes.filter(m => m.id != e.id)
  money = has_name(shapes, "Money")
  float = has_name(shapes, "Float")
  // Tekst, data ani Int nie zmieniają typu żadnego literału.
  if not money && not float && len(shapes.filter(x => len(args_of(x)) > 0)) == 0
    return out
  match e.kind
    DecLit =>
      if money && not float
        return out with literals: found_money(out.literals, e.id)
      return out
    IntLit =>
      // `as Float or 1`, `x = 1` dla zmiennej Float albo Money: bez tego dalsze `/ 2` dzieliłoby całkowicie.
      if has_name(shapes, "Int") || money == float
        return out
      return out with literals: found_int(out.literals, e.id, float)
    Negate n => return want(out, n.value, shape)
    Binary b =>
      if not contains(["+", "-", "*", "/"], b.op)
        return out
      // W `a + b + c + …` każde działanie podaje typ całej lewej stronie: drugi raz nic to nie zmieni.
      key = to_string(e.id) + " " + names.type_text(shape)
      if has_key(out.literals.wanted, key) || is_float(out, b.left) || is_float(out, b.right)
        return out
      out = out with literals: add_wanted(out.literals, key)
      return want(want(out, b.left, shape), b.right, shape)
    ListLit l =>
      for item in args_at(shapes, "List", 0)
        for x in l.items
          out = want(out, x, item)
      return out
    Call c =>
      if has_key(out.env.fns, c.name)
        return out
      return want_call(out, c, shape, shapes)
    MethodCall m => return want_method(out, m, shape, shapes)
    AsType a =>
      match a.alt
        ValueAlt v => return want(out, v.value, shape)
        _ => return out
    _ => return out

fn args_of(shape: TypeExpr) -> List<TypeExpr>
  match shape
    NamedType t => return t.args
    UnionType u => return u.alts

// Argument o numerze place każdego typu o danej nazwie.
fn args_at(shapes: List<TypeExpr>, name: String, place: Int) -> List<TypeExpr>
  found = shapes.filter(x => has_name([x], name) && len(args_of(x)) > place)
  return found.map(x => at(args_of(x), place))

// `to_float(x) * 0.5` w miejscu na Money to błąd typu, a nie kwota.
fn is_float(s: State, e: Expr) -> Bool
  return not is_literal(e) && kind_of(s, e) == "Float"

// Wyrażenie z samych liczb, np. `-0.5` albo `2 * 0.5`: jego typ zależy od miejsca.
fn is_literal(e: Expr) -> Bool
  match e.kind
    IntLit => return true
    DecLit => return true
    FloatLit => return true
    Negate n => return is_literal(n.value)
    Binary b => return contains(["+", "-", "*", "/"], b.op) && is_literal(b.left) && is_literal(b.right)
    _ => return false

fn found_money(l: LiteralPass, id: Int) -> LiteralPass
  if not l.active
    return l
  return l with found: add_money(l.found, id)

fn add_money(found: Literals, id: Int) -> Literals
  return found with money: put(found.money, id, true)

fn found_int(l: LiteralPass, id: Int, float: Bool) -> LiteralPass
  if not l.active
    return l
  return l with found: add_int(l.found, id, float)

fn add_int(found: Literals, id: Int, float: Bool) -> Literals
  if float
    return found with int_float: put(found.int_float, id, true)
  return found with int_money: put(found.int_money, id, true)

fn add_wanted(l: LiteralPass, key: String) -> LiteralPass
  return l with wanted: put(l.wanted, key, true)

fn want_call(s: State, c: Call, shape: TypeExpr, shapes: List<TypeExpr>) -> State
  count = len(c.args)
  if (count == 2 && contains(["round", "sort_by", "drop_key"], c.name)) || (count == 1 && contains(["abs", "distinct"], c.name))
    return want(s, at(c.args, 0).value, shape)
  if (count == 1 && c.name == "sum") || (count == 2 && c.name == "at")
    return want(s, at(c.args, 0).value, list_of(shape))
  if count != 3 || not contains(["put", "replace_at"], c.name)
    return s
  var values = args_at(shapes, "Map", 1)
  if c.name == "replace_at"
    values = args_at(shapes, "List", 0)
  var out = want(s, at(c.args, 0).value, shape)
  for x in values
    out = want(out, at(c.args, 2).value, x)
  return out

fn want_method(s: State, m: MethodCall, shape: TypeExpr, shapes: List<TypeExpr>) -> State
  if m.name == "filter" || m.name == "reverse"
    return want(s, m.object, shape)
  if m.name != "map" || len(m.args) == 0
    return s
  // Lambda jest ostatnia i w lista.map(lambda), i w threads.map(lista, lambda).
  lambda = at(m.args, len(m.args) - 1).value.kind as Lambda or return s
  var out = s
  for item in args_at(shapes, "List", 0)
    match lambda.body
      ExprBody b => out = want(out, b.value, item)
      BlockBody b => out = want_returns(out, b.steps, item)
  return out

fn want_returns(s: State, steps: List<Stmt>, shape: TypeExpr) -> State
  var out = s
  for step in steps
    match step
      ReturnStmt r =>
        match r.value
          Expr e => out = want(out, e, shape)
          NoExpr => out = out
      IfStmt i =>
        out = want_returns(out, i.then, shape)
        match i.otherwise
          Body b => out = want_returns(out, b.steps, shape)
          NoBody => out = out
      ForStmt f => out = want_returns(out, f.body, shape)
      WhileStmt w => out = want_returns(out, w.body, shape)
      MatchStmt m =>
        for arm in m.arms
          out = want_returns(out, arm.body, shape)
      _ => out = out
  return out

fn want_result(s: State, e: Expr) -> State
  shape = s.result as TypeExpr or return s
  if s.lambda.depth > 0
    return s
  return want(s, e, shape)

fn want_same(s: State, items: List<Expr>) -> State
  if is_idle(s)
    return s
  found = types_of(s, items.filter(x => not is_literal(x)))
  var out = s
  for x in items
    for t in found
      out = want(out, x, t.shape)
  return out

fn want_args(s: State, name: String, args: List<Arg>) -> State
  if is_idle(s)
    return s
  match names.find_fn(s.env, name)
    names.FnEntry f => return want_params(s, f.decl.params, args)
    NoKey => _ = args
  var out = s
  for a in args
    match a.name
      Named n =>
        match field_type(out.env, names.named(name), n.name)
          TypeExpr t => out = want(out, a.value, t)
          NoType => out = out
      NoName => out = out
  if name == "put" && len(args) == 3
    found = entry_in(out.env, type_of(out, at(args, 0).value)) as Entry or return out
    return want(out, at(args, 2).value, found.value)
  if (name == "contains" && len(args) == 2) || (name == "replace_at" && len(args) == 3)
    item = elem_in(out.env, type_of(out, at(args, 0).value)) as TypeExpr or return out
    return want(out, at(args, len(args) - 1).value, item)
  return out

fn want_params(s: State, params: List<Param>, args: List<Arg>) -> State
  var out = s
  var place = 0
  for a in args
    match param_for(params, a, place)
      Param p => out = want(out, a.value, p.shape)
      NoParam => out = out
    place = place + 1
  return out

fn mix(s: State, e: Expr, what: String, items: List<Expr>) -> State
  if s.literals.active
    return s
  found = types_of(s, items)
  for int in found
    for real in found
      if blend(s.env, real.shape, int.shape)
        pair = shown(s.env, int.shape) + " i " + shown(s.env, real.shape)
        message = what + " łączy " + pair + to_real(s, real.shape, int.source)
        return s with mixes: s.mixes + [Mix(id: e.id, diag: diag(s.path, e.line, message))]
  return s
