fn reals_of(env: names.Env, caps: List<Param>) -> Reals
  var out = Reals(names: empty_map(), fields: empty_map(), scenery: false)
  // Typy i wszystkie funkcje wbudowane, które robią Float albo Money z czegoś innego. Nową trzeba tu dopisać.
  for name in ["Float", "Money", "to_float", "parse_float", "sqrt", "to_money", "parse_money"]
    out = add_real(out, name)
  var before = 0
  while len(out.names) != before
    before = len(out.names)
    for t in env.type_list
      match t.decl.body
        Rhs r => out = add_real_union(out, t.decl.name, r.alts)
        RecordBody => out = out
  for t in env.type_list
    match t.decl.body
      Rhs => out = out
      RecordBody r => out = add_real_fields(out, r.fields)
  for f in env.fn_list
    if real_signature(out, f.decl)
      out = add_real(out, f.decl.name)
  return out with scenery: real_params(out, caps)

fn add_real(real: Reals, name: String) -> Reals
  return real with names: put(real.names, name, true)

// Unia prowadzi do tego, co ma wprost, a do pól wariantu dopiero sam wariant.
fn add_real_union(real: Reals, name: String, alts: List<TypeExpr>) -> Reals
  var out = real
  var whole = has_key(real.names, name)
  for x in alts
    match x
      NamedType t =>
        if t.fields is NoFields
          whole = whole || real_shape(out, x)
        else if real_shape(out, x)
          out = add_real(out, t.name)
      UnionType => whole = whole || real_shape(out, x)
  if not whole
    return out
  // Wariant prowadzi z powrotem do unii: `x = Free` ma typ `type Cost = Free | Money`.
  out = add_real(out, name)
  for x in alts
    match x
      NamedType t => out = add_real(out, t.name)
      UnionType => _ = x
  return out

fn add_real_fields(real: Reals, fields: List<Field>) -> Reals
  var out = real
  for f in fields
    if real_shape(out, f.shape)
      out = out with fields: put(out.fields, f.name, true)
  return out

fn real_type(real: Reals, decl: TypeDecl) -> Bool
  return real_decl(real, decl)

fn real_fn(real: Reals, decl: FnDecl) -> Bool
  if real_signature(real, decl) || real_body(real, decl.body)
    return true
  for p in decl.properties
    if real.scenery || real_expr(real, p.test)
      return true
  for x in decl.examples
    if real_test(real, x.steps)
      return true
  return false

fn real_test(real: Reals, steps: List<Stmt>) -> Bool
  return real.scenery || real_steps(real, steps)

fn real_decl(real: Reals, decl: TypeDecl) -> Bool
  match decl.body
    Rhs r => return real_shapes(real, r.alts)
    RecordBody r => return real_fields(real, r.fields)

fn real_signature(real: Reals, decl: FnDecl) -> Bool
  result = decl.result as TypeExpr or return real_params(real, decl.params)
  return real_shape(real, result) || real_params(real, decl.params)

fn real_params(real: Reals, params: List<Param>) -> Bool
  for p in params
    if real_shape(real, p.shape)
      return true
  return false

fn real_fields(real: Reals, fields: List<Field>) -> Bool
  for f in fields
    if real_shape(real, f.shape)
      return true
  return false

fn real_shapes(real: Reals, shapes: List<TypeExpr>) -> Bool
  for x in shapes
    if real_shape(real, x)
      return true
  return false

fn real_shape(real: Reals, shape: TypeExpr) -> Bool
  match shape
    UnionType u => return real_shapes(real, u.alts)
    NamedType t =>
      if has_key(real.names, t.name) || real_shapes(real, t.args)
        return true
      match t.cond
        Cond c =>
          if real_expr(real, c.test)
            return true
        NoCond => _ = t
      match t.fields
        Fields f => return real_fields(real, f.list)
        NoFields => return false

fn real_body(real: Reals, body: MaybeBody) -> Bool
  match body
    Body b => return real_steps(real, b.steps)
    NoBody => return false

fn real_steps(real: Reals, steps: List<Stmt>) -> Bool
  for step in steps
    if real_step(real, step)
      return true
  return false

fn real_step(real: Reals, step: Stmt) -> Bool
  match step
    SetStmt s => return real_expr(real, s.value)
    ExprStmt s => return real_expr(real, s.value)
    ReturnStmt s => return real_maybe(real, s.value)
    IfStmt s => return real_expr(real, s.cond) || real_steps(real, s.then) || real_body(real, s.otherwise)
    ForStmt s => return real_expr(real, s.list) || real_steps(real, s.body)
    WhileStmt s => return real_expr(real, s.cond) || real_steps(real, s.body)
    MatchStmt s =>
      for arm in s.arms
        if real_patterns(real, arm.patterns) || real_steps(real, arm.body)
          return true
      return real_exprs(real, s.subjects)

fn real_patterns(real: Reals, patterns: List<Pattern>) -> Bool
  for p in patterns
    match p
      NamePattern n =>
        if has_key(real.names, n.name)
          return true
      ListPattern l =>
        if real_patterns(real, l.items)
          return true
      _ => _ = p
  return false

fn real_maybe(real: Reals, e: MaybeExpr) -> Bool
  match e
    Expr x => return real_expr(real, x)
    NoExpr => return false

fn real_exprs(real: Reals, items: List<Expr>) -> Bool
  for x in items
    if real_expr(real, x)
      return true
  return false

fn real_args(real: Reals, args: List<Arg>) -> Bool
  for a in args
    match a.name
      Named n =>
        if has_key(real.fields, n.name)
          return true
      NoName => _ = a
    if real_expr(real, a.value)
      return true
  return false

fn real_expr(real: Reals, e: Expr) -> Bool
  match e.kind
    DecLit => return true
    FloatLit => return true
    Ident i => return has_key(real.names, i.name)
    Call c => return has_key(real.names, c.name) || real_args(real, c.args)
    MethodCall m => return real_shapes(real, m.types) || real_expr(real, m.object) || real_args(real, m.args)
    FieldOf f => return has_key(real.fields, f.name) || real_expr(real, f.object)
    NotOp n => return real_expr(real, n.value)
    Negate n => return real_expr(real, n.value)
    TryOp t => return real_expr(real, t.value)
    Binary b => return real_expr(real, b.left) || real_expr(real, b.right)
    IsType i => return real_shape(real, i.shape) || real_expr(real, i.value)
    AsType a => return real_shape(real, a.shape) || real_expr(real, a.value) || real_alt(real, a.alt)
    ListLit l => return real_exprs(real, l.items)
    WithFields w =>
      for x in w.fields
        if has_key(real.fields, x.name) || real_expr(real, x.value)
          return true
      return real_expr(real, w.value)
    HtmlLit h =>
      for part in h.parts
        match part
          HtmlValue v =>
            if real_expr(real, v.value)
              return true
          HtmlText => _ = part
      return false
    Lambda l =>
      match l.body
        ExprBody b => return real_expr(real, b.value)
        BlockBody b => return real_steps(real, b.steps)
    _ => return false

fn real_alt(real: Reals, alt: MaybeAlt) -> Bool
  match alt
    ValueAlt v => return real_expr(real, v.value)
    ReturnAlt r => return real_maybe(real, r.value)
    BlockAlt b => return real_steps(real, b.steps)
    NoAlt => return false
