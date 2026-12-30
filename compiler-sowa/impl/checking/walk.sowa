fn calls_in(steps: List<Stmt>) -> List<CallAt>
  return block_calls([], steps)

fn block_calls(found: List<CallAt>, steps: List<Stmt>) -> List<CallAt>
  var out = found
  for step in steps
    match step
      SetStmt s => out = expr_calls(out, s.value)
      ExprStmt s => out = expr_calls(out, s.value)
      ReturnStmt s => out = maybe_calls(out, s.value)
      IfStmt s =>
        out = block_calls(expr_calls(out, s.cond), s.then)
        match s.otherwise
          Body b => out = block_calls(out, b.steps)
          NoBody => out = out
      ForStmt s => out = block_calls(expr_calls(out, s.list), s.body)
      WhileStmt s => out = block_calls(expr_calls(out, s.cond), s.body)
      MatchStmt s =>
        for x in s.subjects
          out = expr_calls(out, x)
        for arm in s.arms
          out = block_calls(out, arm.body)
  return out

fn maybe_calls(found: List<CallAt>, e: MaybeExpr) -> List<CallAt>
  match e
    Expr x => return expr_calls(found, x)
    NoExpr => return found

fn args_calls(found: List<CallAt>, args: List<Arg>) -> List<CallAt>
  var out = found
  for a in args
    out = expr_calls(out, a.value)
  return out

fn expr_calls(found: List<CallAt>, e: Expr) -> List<CallAt>
  match e.kind
    Call c => return args_calls(found + [CallAt(name: c.name, line: e.line)], c.args)
    MethodCall m => return args_calls(expr_calls(found, m.object), m.args)
    HtmlLit h =>
      var out = found
      for part in h.parts
        match part
          HtmlValue v => out = expr_calls(out, v.value)
          HtmlText => out = out
      return out
    ListLit l =>
      var out = found
      for x in l.items
        out = expr_calls(out, x)
      return out
    FieldOf f => return expr_calls(found, f.object)
    NotOp n => return expr_calls(found, n.value)
    Negate n => return expr_calls(found, n.value)
    TryOp t => return expr_calls(found, t.value)
    Binary b => return expr_calls(expr_calls(found, b.left), b.right)
    IsType i => return expr_calls(found, i.value)
    AsType a =>
      out = expr_calls(found, a.value)
      match a.alt
        ValueAlt v => return expr_calls(out, v.value)
        ReturnAlt r => return maybe_calls(out, r.value)
        BlockAlt b => return block_calls(out, b.steps)
        NoAlt => return out
    WithFields w =>
      var out = expr_calls(found, w.value)
      for x in w.fields
        out = expr_calls(out, x.value)
      return out
    Lambda l =>
      match l.body
        ExprBody b => return expr_calls(found, b.value)
        BlockBody b => return block_calls(found, b.steps)
    _ => return found
