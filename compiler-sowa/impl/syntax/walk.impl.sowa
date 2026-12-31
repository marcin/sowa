fn exprs(steps: List<Stmt>) -> List<Expr>
  return add_steps([], steps)

fn exprs_of(expr: Expr) -> List<Expr>
  return add_expr([], expr)

fn add_steps(found: List<Expr>, steps: List<Stmt>) -> List<Expr>
  var out = found
  for s in steps
    match s
      SetStmt x => out = add_expr(out, x.value)
      ExprStmt x => out = add_expr(out, x.value)
      ReturnStmt x => out = add_maybe(out, x.value)
      IfStmt x =>
        out = add_steps(add_expr(out, x.cond), x.then)
        match x.otherwise
          Body b => out = add_steps(out, b.steps)
          NoBody => _ = s
      ForStmt x => out = add_steps(add_expr(out, x.list), x.body)
      WhileStmt x => out = add_steps(add_expr(out, x.cond), x.body)
      MatchStmt x =>
        out = add_all(out, x.subjects)
        for arm in x.arms
          out = add_steps(out, arm.body)
  return out

fn add_all(found: List<Expr>, exprs: List<Expr>) -> List<Expr>
  var out = found
  for x in exprs
    out = add_expr(out, x)
  return out

fn add_maybe(found: List<Expr>, value: MaybeExpr) -> List<Expr>
  match value
    Expr x => return add_expr(found, x)
    NoExpr => return found

fn add_expr(found: List<Expr>, expr: Expr) -> List<Expr>
  return add_inner(found, expr.kind) + [expr]

fn add_inner(found: List<Expr>, kind: ExprKind) -> List<Expr>
  match kind
    HtmlLit h =>
      var out = found
      for part in h.parts
        match part
          HtmlValue v => out = add_expr(out, v.value)
          HtmlText => _ = part
      return out
    ListLit l => return add_all(found, l.items)
    Call c => return add_args(found, c.args)
    MethodCall m => return add_args(add_types(add_expr(found, m.object), m.types), m.args)
    FieldOf f => return add_expr(found, f.object)
    NotOp n => return add_expr(found, n.value)
    Negate n => return add_expr(found, n.value)
    TryOp t => return add_expr(found, t.value)
    Binary b => return add_expr(add_expr(found, b.left), b.right)
    IsType i => return add_type(add_expr(found, i.value), i.shape)
    AsType a => return add_alt(add_type(add_expr(found, a.value), a.shape), a.alt)
    WithFields w =>
      var out = add_expr(found, w.value)
      for field in w.fields
        out = add_expr(out, field.value)
      return out
    Lambda l =>
      match l.body
        ExprBody b => return add_expr(found, b.value)
        BlockBody b => return add_steps(found, b.steps)
    _ => return found

fn add_args(found: List<Expr>, args: List<Arg>) -> List<Expr>
  var out = found
  for a in args
    out = add_expr(out, a.value)
  return out

fn add_alt(found: List<Expr>, alt: MaybeAlt) -> List<Expr>
  match alt
    ValueAlt v => return add_expr(found, v.value)
    ReturnAlt r => return add_maybe(found, r.value)
    BlockAlt b => return add_steps(found, b.steps)
    NoAlt => return found

fn add_types(found: List<Expr>, shapes: List<TypeExpr>) -> List<Expr>
  var out = found
  for t in shapes
    out = add_type(out, t)
  return out

fn add_type(found: List<Expr>, shape: TypeExpr) -> List<Expr>
  match shape
    UnionType u => return add_types(found, u.alts)
    NamedType t =>
      var out = add_types(found, t.args)
      match t.cond
        Cond c => out = add_expr(out, c.test)
        NoCond => _ = shape
      match t.fields
        Fields f =>
          for field in f.list
            out = add_type(out, field.shape)
        NoFields => _ = shape
      return out
