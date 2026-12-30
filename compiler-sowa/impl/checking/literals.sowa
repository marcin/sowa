// Typ literału wynika z miejsca (parametr, wynik, pole, zmienna, element listy, `as Money`) albo z drugiej
// strony działania. `var sum = 0`, do której trafia kwota, trzyma kwotę od początku. Widać to dopiero
// dalej w kodzie, więc przebieg powtarza się, aż przestanie przybywać takich zmiennych.
fn money_literals(env: names.Env, files: List<SourceFile>, docs: List<List<Stmt>>) -> Literals
  real = reals_of(env, scenery(env))
  var before = -1
  var pass = LiteralPass(active: true, found: no_literals(), grown: empty_map(), wanted: empty_map())
  while len(pass.grown) != before
    before = len(pass.grown)
    pass = next_pass(env, real, files, docs, pass.grown)
  return pass.found

fn no_literals() -> Literals
  return Literals(money: empty_map(), int_float: empty_map(), int_money: empty_map())

fn scenery(env: names.Env) -> List<Param>
  found = names.find_fn(env, "main") as names.FnEntry or return []
  return found.decl.params

// Sprawdza tylko kod, w którym może stać Float albo Money.
fn next_pass(
  env: names.Env, real: Reals, files: List<SourceFile>, docs: List<List<Stmt>>, grown: Map<Int, TypeExpr>
) -> LiteralPass
  caps = scenery(env)
  var s = new_state(env, LiteralPass(active: true, found: no_literals(), grown: grown, wanted: empty_map()))
  for file in files
    for t in file.tests
      if real_test(real, t.steps)
        s = check_steps(in_params(s, caps), t.steps)
    for item in file.items
      match item
        TypeDecl t =>
          if real_type(real, t)
            s = pass_type(in_params(s, []), t)
        FnDecl d =>
          if real_fn(real, d)
            s = pass_fn(s, d, caps)
  for steps in docs
    if real_test(real, steps)
      s = check_steps(in_params(s, caps), steps)
  return s.literals

fn pass_type(s: State, decl: TypeDecl) -> State
  match decl.body
    RecordBody r => return check_field_conds(s, r.fields)
    Rhs r =>
      var out = s
      for x in r.alts
        out = check_conds(out, x)
      return out

fn pass_fn(s: State, d: FnDecl, caps: List<Param>) -> State
  var out = in_params(s, []) with owner: d.name, result: d.result
  for p in d.params
    out = declare(check_conds(out, p.shape), p.name, false, p.line, p.shape)
  match d.result
    TypeExpr r => out = check_conds(out, r)
    NoType => out = out
  match d.body
    Body b => out = check_steps(out, b.steps)
    NoBody => out = out
  out = in_params(out, caps + d.params) with owner: "", result: NoType
  for p in d.properties
    out = check_expr(out, p.test)
  for x in d.examples
    out = check_steps(in_params(out, caps), x.steps)
  return out
