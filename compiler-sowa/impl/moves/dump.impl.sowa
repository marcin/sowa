type Walk
  desc Wyrażenia w kolejności z pliku, najpierw całe, potem jego części, i lambdy z nazwami, które z nich widać.

  exprs: List<Expr>
  lambdas: List<Scoped>

type Scoped
  param: String
  body: LambdaBody
  seen: Names

fn dump(env: names.Env) -> String
  var parts = []
  for f in env.fn_list
    match f.body
      Body b => parts = parts + [fn_text(f.decl, b.steps)]
      NoBody => _ = f
  return join(parts, "")

fn fn_text(decl: FnDecl, steps: List<Stmt>) -> String
  scope = with_names(bound(steps), decl.params.map(p => p.name))
  w = walk_steps(Walk(exprs: [], lambdas: []), steps, scope)
  var known = body_moves(steps, empty_map())
  var lines = ["fn " + decl.name, " body" + marks(w.exprs, known, empty_map())]
  lines = lines + variables(steps, w.exprs, scope, known)
  var i = 0
  for l in w.lambdas
    alone = lambda_moves(l.body, empty_map(), known)
    next = lambda_moves(l.body, drop_key(l.seen, l.param), known)
    lines = lines + [" lambda " + to_string(i) + " alone" + marks(w.exprs, alone, known), " lambda " + to_string(i) + marks(w.exprs, next, known)]
    known = next
    i = i + 1
  if i > 0
    lines = lines + variables(steps, w.exprs, scope, known)
  lines = lines + [" assigned" + joined(sorted(assigned(steps)))]
  for p in decl.params
    lines = lines + [" type" + joined(sorted(type_names(p.shape)))]
  match decl.result
    NoType => _ = decl
    TypeExpr t => lines = lines + [" type" + joined(sorted(type_names(t)))]
  i = 0
  for e in w.exprs
    lines = lines + part(i, e, known)
    i = i + 1
  return join(lines, "\n") + "\n"

fn joined(xs: List<String>) -> String
  return join(xs.map(x => " " + x), "")

fn sorted(xs: Names) -> List<String>
  return sort_by(keys(xs), x => x)

// Wyrażenia, które są w a, a nie ma ich w b: numer, linia i m (moved), t (takes) albo v (takes_value).
fn marks(es: List<Expr>, a: Moves, b: Moves) -> String
  var found = []
  var i = 0
  for e in es
    key = 3 * e.id
    m = if_new(has_key(a, key), has_key(b, key), "m")
    t = if_new(has_key(a, key + 1), has_key(b, key + 1), "t")
    flags = m + t + if_new(has_key(a, key + 2), has_key(b, key + 2), "v")
    if flags != ""
      found = found + [to_string(i) + ":" + to_string(e.line) + flags]
    i = i + 1
  return joined(found)

fn if_new(now: Bool, before: Bool, flag: String) -> String
  if now && not before
    return flag
  return ""

fn variables(steps: List<Stmt>, es: List<Expr>, scope: Names, known: Moves) -> List<String>
  var lines = []
  for n in sorted(scope)
    kept = keep_one(steps, n, known)
    lines = lines + [" " + n + " taken " + to_string(taken_any(steps, n, known)) + " split " + to_string(split_kept(steps, n, known))
      + " lent" + lent_text(lent_to(steps, n, known)) + " keep" + marks(es, known, kept)]
  var places = empty_map()
  var i = 0
  for e in es
    places = put(places, e.id, i)
    i = i + 1
  refs = ref_lets(steps, known).map(id => to_string(get(places, id)))
  return lines + [" refs" + joined(refs)]

fn lent_text(l: MaybeLent) -> String
  match l
    Kept => return " no"
    Lent x => return joined(x.args.map(a => a.call + "/" + to_string(len(a.args)) + "/" + to_string(a.index)))

fn part(i: Int, e: Expr, known: Moves) -> List<String>
  match e.kind
    Call c =>
      xs = c.args.map(a => a.value)
      orders = " args" + numbers(args_order(xs)) + " call" + numbers(call_order(c.name, xs))
      return [" " + to_string(i) + orders, names_text(i, e, known)]
    Binary b => return [" " + to_string(i) + " right_first " + to_string(right_first(b.left, b.right)), names_text(i, e, known)]
    WithFields _ => return [names_text(i, e, known)]
    Lambda _ => return [names_text(i, e, known)]
    AsType _ => return [names_text(i, e, known)]
    MethodCall _ => return [names_text(i, e, known)]
    _ => return []

fn numbers(xs: List<Int>) -> String
  return joined(xs.map(x => to_string(x)))

fn names_text(i: Int, e: Expr, known: Moves) -> String
  found = sorted(expr_names(e))
  taken = found.filter(n => taken_in(e, n, known))
  return " " + to_string(i) + " names" + joined(found) + " taken" + joined(taken)

fn with_names(known: Names, added: List<String>) -> Names
  var all = known
  for n in added
    all = put(all, n, true)
  return all

// Nazwy, które blok wprowadza sam: zmienne, element for i wartość gałęzi match.
fn bound(steps: List<Stmt>) -> Names
  return with_names(assigned(steps), binders(steps))

fn binders(steps: List<Stmt>) -> List<String>
  var found = []
  for s in steps
    match s
      IfStmt x =>
        found = found + binders(x.then)
        match x.otherwise
          Body b => found = found + binders(b.steps)
          NoBody => _ = s
      WhileStmt x => found = found + binders(x.body)
      ForStmt x => found = found + [x.name] + binders(x.body)
      MatchStmt x =>
        for a in x.arms
          found = found + pattern_names(a.patterns) + binders(a.body)
      _ => _ = s
  return found

fn pattern_names(patterns: List<Pattern>) -> List<String>
  var found = []
  for p in patterns
    match p
      BindPattern b => found = found + [b.name]
      NamePattern n =>
        match n.bind
          Named x => found = found + [x.name]
          NoName => _ = n
      ListPattern l => found = found + pattern_names(l.items)
      _ => _ = p
  return found

fn walk_steps(start: Walk, steps: List<Stmt>, scope: Names) -> Walk
  var w = start
  for s in steps
    w = walk_step(w, s, scope)
  return w

fn walk_step(w: Walk, s: Stmt, scope: Names) -> Walk
  match s
    SetStmt x => return walk(w, x.value, scope)
    ReturnStmt x => return walk_maybe(w, x.value, scope)
    ExprStmt x => return walk(w, x.value, scope)
    IfStmt x =>
      then = walk_steps(walk(w, x.cond, scope), x.then, scope)
      match x.otherwise
        Body b => return walk_steps(then, b.steps, scope)
        NoBody => return then
    ForStmt x => return walk_steps(walk(w, x.list, scope), x.body, scope)
    WhileStmt x => return walk_steps(walk(w, x.cond, scope), x.body, scope)
    MatchStmt x =>
      var arms = walk_all(w, x.subjects, scope)
      for a in x.arms
        arms = walk_steps(arms, a.body, scope)
      return arms

fn walk_maybe(w: Walk, e: MaybeExpr, scope: Names) -> Walk
  match e
    Expr x => return walk(w, x, scope)
    NoExpr => return w

fn walk_all(start: Walk, es: List<Expr>, scope: Names) -> Walk
  var w = start
  for e in es
    w = walk(w, e, scope)
  return w

fn walk_types(start: Walk, ts: List<TypeExpr>, scope: Names) -> Walk
  var w = start
  for t in ts
    w = walk_type(w, t, scope)
  return w

fn walk_type(start: Walk, t: TypeExpr, scope: Names) -> Walk
  match t
    UnionType u => return walk_types(start, u.alts, scope)
    NamedType n =>
      var w = walk_types(start, n.args, scope)
      match n.cond
        Cond c => w = walk(w, c.test, scope)
        NoCond => _ = n
      match n.fields
        Fields f => return walk_types(w, f.list.map(x => x.shape), scope)
        NoFields => return w

fn walk(start: Walk, e: Expr, scope: Names) -> Walk
  w = start with exprs: start.exprs + [e]
  match e.kind
    HtmlLit h =>
      var parts = w
      for p in h.parts
        match p
          HtmlValue v => parts = walk(parts, v.value, scope)
          HtmlText t => _ = t
      return parts
    ListLit l => return walk_all(w, l.items, scope)
    Call c => return walk_all(w, c.args.map(a => a.value), scope)
    MethodCall m => return walk_all(walk_types(walk(w, m.object, scope), m.types, scope), m.args.map(a => a.value), scope)
    FieldOf f => return walk(w, f.object, scope)
    NotOp x => return walk(w, x.value, scope)
    Negate x => return walk(w, x.value, scope)
    TryOp x => return walk(w, x.value, scope)
    Binary b => return walk(walk(w, b.left, scope), b.right, scope)
    IsType x => return walk_type(walk(w, x.value, scope), x.shape, scope)
    AsType x =>
      value = walk_type(walk(w, x.value, scope), x.shape, scope)
      match x.alt
        ReturnAlt a => return walk_maybe(value, a.value, scope)
        ValueAlt a => return walk(value, a.value, scope)
        BlockAlt a => return walk_steps(value, a.steps, scope)
        NoAlt => return value
    WithFields x => return walk_all(walk(w, x.value, scope), x.fields.map(f => f.value), scope)
    Lambda l =>
      known = w with lambdas: w.lambdas + [Scoped(param: l.param, body: l.body, seen: scope)]
      inner = put(scope, l.param, true)
      match l.body
        ExprBody b => return walk(known, b.value, inner)
        BlockBody b => return walk_steps(known, b.steps, with_names(inner, keys(bound(b.steps))))
    _ => return w
