// Uprawnienie idzie tylko przez parametry i nie ma drugiej nazwy, więc wystarczy przejść od main za
// argumentami wywołań. next to pary (funkcja, parametr), do których zasób trafia, każda raz, a names
// to nazwy zasobu w tym miejscu: parametr funkcji i `tx` z transaction.
type Flow
  s: State
  resource: String
  only: List<String>
  next: List<Step>
  file: SourceFile
  names: List<String>

type Step
  owner: String
  param: String

fn check_only(s: State, project: load.Project) -> State
  var out = s
  for e in load.section(project.toml, "resources.test")
    if load.toml_field(e.value, "only") is not NoKey
      out = err_in(out, "sowa.toml", e.line, "[resources.test] " + e.key + ": only działa tylko w [resources]")
  for e in load.section(project.toml, "resources")
    match load.toml_field(e.value, "only")
      load.TomlValue v => out = check_list(out, project, e, v)
      NoKey => _ = e
  return out

fn check_list(s: State, project: load.Project, e: load.TomlEntry, value: load.TomlValue) -> State
  start = "[resources] " + e.key + ": only"
  only = module_names(value)
  if len(only) == 0
    return err_in(s, "sowa.toml", e.line, start + " musi być listą modułów, np. [\"main\"]")
  known = project.files.map(f => f.module)
  var out = s
  for m in only
    if not contains(known, m)
      end = "; moduł to ścieżka w " + project.src_dir + "/ bez rozszerzenia"
      out = err_in(out, "sowa.toml", e.line, start + ": nie ma modułu " + m + end)
  return follow(out, e.key, only)

// Pusta lista: to nie jest lista tekstów.
fn module_names(value: load.TomlValue) -> List<String>
  var out = []
  match value
    load.TomlList l =>
      for x in l.items
        match x
          load.TomlText t => out = out + [t.text]
          _ => return []
    _ => return []
  return out

fn follow(s: State, resource: String, only: List<String>) -> State
  main = names.find_fn(s.env, "main") as names.FnEntry or return s
  first = Step(owner: "main", param: resource)
  var flow = Flow(s: s, resource: resource, only: only, next: [first], file: main.file, names: [])
  var i = 0
  while i < len(flow.next)
    step = at(flow.next, i)
    match names.find_fn(s.env, step.owner)
      names.FnEntry f => flow = fn_flow(flow, f, step.param)
      NoKey => _ = step
    i = i + 1
  return flow.s

fn fn_flow(flow: Flow, f: names.FnEntry, param: String) -> Flow
  imp = f.imp as names.FnSource or return flow
  match imp.decl.body
    Body b => return steps_flow(flow with file: imp.file, names: [param], b.steps)
    NoBody => return flow

fn steps_flow(flow: Flow, steps: List<Stmt>) -> Flow
  var out = flow
  for step in steps
    match step
      SetStmt x => out = expr_flow(out, x.value)
      ExprStmt x => out = expr_flow(out, x.value)
      ReturnStmt x => out = maybe_flow(out, x.value)
      IfStmt x =>
        out = steps_flow(expr_flow(out, x.cond), x.then)
        match x.otherwise
          Body b => out = steps_flow(out, b.steps)
          NoBody => _ = x
      ForStmt x => out = steps_flow(expr_flow(out, x.list), x.body)
      WhileStmt x => out = steps_flow(expr_flow(out, x.cond), x.body)
      MatchStmt x =>
        out = exprs_flow(out, x.subjects)
        for arm in x.arms
          out = steps_flow(out, arm.body)
  return out

fn maybe_flow(flow: Flow, e: MaybeExpr) -> Flow
  match e
    Expr x => return expr_flow(flow, x)
    NoExpr => return flow

fn exprs_flow(flow: Flow, items: List<Expr>) -> Flow
  var out = flow
  for x in items
    out = expr_flow(out, x)
  return out

fn args_flow(flow: Flow, args: List<Arg>) -> Flow
  return exprs_flow(flow, args.map(a => a.value))

fn expr_flow(flow: Flow, e: Expr) -> Flow
  match e.kind
    Call c => return args_flow(call_flow(flow, c), c.args)
    MethodCall m => return method_flow(flow, m, e.line)
    HtmlLit h =>
      var out = flow
      for part in h.parts
        match part
          HtmlValue v => out = expr_flow(out, v.value)
          HtmlText => _ = part
      return out
    ListLit l => return exprs_flow(flow, l.items)
    FieldOf f => return expr_flow(flow, f.object)
    NotOp n => return expr_flow(flow, n.value)
    Negate n => return expr_flow(flow, n.value)
    TryOp t => return expr_flow(flow, t.value)
    Binary b => return expr_flow(expr_flow(flow, b.left), b.right)
    IsType i => return expr_flow(flow, i.value)
    AsType a =>
      out = expr_flow(flow, a.value)
      match a.alt
        ValueAlt v => return expr_flow(out, v.value)
        ReturnAlt r => return maybe_flow(out, r.value)
        BlockAlt b => return steps_flow(out, b.steps)
        NoAlt => return out
    WithFields w => return exprs_flow(expr_flow(flow, w.value), w.fields.map(f => f.value))
    Lambda l =>
      match l.body
        ExprBody b => return expr_flow(flow, b.value)
        BlockBody b => return steps_flow(flow, b.steps)
    _ => return flow

// Argument, którego parametr jest uprawnieniem, prowadzi do następnej funkcji.
fn call_flow(flow: Flow, c: Call) -> Flow
  f = names.find_fn(flow.s.env, c.name) as names.FnEntry or return flow
  var out = flow
  var place = 0
  for a in c.args
    match param_for(f.decl.params, a, place)
      Param p =>
        step = Step(owner: c.name, param: p.name)
        if resource_name(flow, a.value) != "" && cap_of(p.shape) != "" && not contains(out.next, step)
          out = out with next: out.next + [step]
      NoParam => _ = a
    if a.name == NoName
      place = place + 1
  return out

fn resource_name(flow: Flow, e: Expr) -> String
  match e.kind
    Ident i =>
      if contains(flow.names, i.name)
        return i.name
      return ""
    _ => return ""

fn method_flow(flow: Flow, m: MethodCall, line: Int) -> Flow
  name = resource_name(flow, m.object)
  if name == ""
    return args_flow(expr_flow(flow, m.object), m.args)
  var out = flow
  if not contains(flow.only, flow.file.module)
    start = name + "." + m.name + ": zasobu " + flow.resource + " można używać tylko w " + join(flow.only, ", ")
    end = flow.file.module + "; wywołaj funkcję stamtąd i przekaż jej " + name
    message = start + " (only w sowa.toml), a to moduł " + end
    out = out with s: err_in(out.s, flow.file.path, line, message)
  if m.name != "transaction"
    return args_flow(out, m.args)
  for a in m.args
    out = expr_flow(out with names: flow.names + lambda_names(a.value), a.value) with names: flow.names
  return out

fn lambda_names(e: Expr) -> List<String>
  match e.kind
    Lambda l => return [l.param]
    _ => return []
