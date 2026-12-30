fn new_state(env: names.Env, literals: LiteralPass) -> State
  return State(
    env: env, homes: variant_homes(env), path: "", owner: "", result: NoType, scopes: no_vars(), overlay: [],
    errors: [], warnings: [], lambda: InLambda(depth: 0, each: "", owner: "", outside: -1), body: [], matched: [],
    literals: literals, mixes: []
  )

// Pierwszy alfabetycznie typ, w którym zapisano wariant.
fn variant_homes(env: names.Env) -> Map<String, String>
  var out = empty_map()
  for t in env.type_list
    for x in terms_of(env, t.decl.name)
      match x
        NamedType n =>
          if not has_key(out, n.name)
            out = put(out, n.name, t.decl.name)
        UnionType => out = out
  return out

fn diag(file: String, line: Int, message: String) -> Diag
  return Diag(file: file, line: line as Int(α >= 0) or 0, message: message)

fn err(s: State, line: Int, message: String) -> State
  return s with errors: s.errors + [diag(s.path, line, message)]

fn err_in(s: State, file: String, line: Int, message: String) -> State
  return s with errors: s.errors + [diag(file, line, message)]

fn warn_in(s: State, file: String, line: Int, message: String) -> State
  return s with warnings: s.warnings + [diag(file, line, message)]

// ---------- zmienne ----------

fn no_vars() -> Scopes
  return Scopes(all: [], vars: empty_map(), height: 0, floor: 0, visible: empty_map(), done: [])

fn in_params(s: State, params: List<Param>) -> State
  var out = s with scopes: no_vars()
  for p in params
    out = declare(out, p.name, false, p.line, p.shape)
  return out

fn open_scope(s: State) -> State
  return s with scopes: open_top(s.scopes)

fn open_top(scopes: Scopes) -> Scopes
  return scopes with floor: scopes.height

fn close_scope(s: State, floor: Int) -> State
  return s with scopes: close_top(s.scopes, floor)

fn close_top(scopes: Scopes, floor: Int) -> Scopes
  first = scopes.floor
  end = scopes.height
  var out = scopes
  var i = first
  while i < end
    out = hide(out, i)
    i = i + 1
  return out with height: first, floor: floor

fn hide(scopes: Scopes, place: Int) -> Scopes
  v = var_at(scopes, place) as Var or return scopes
  if v.hides == -2
    return scopes with done: scopes.done + [v]
  return scopes with visible: put(scopes.visible, v.name, v.hides), done: scopes.done + [v]

fn declare(s: State, name: String, is_var: Bool, line: Int, shape: MaybeType) -> State
  return s with scopes: push(s.scopes, name, is_var, line, shape)

fn push(scopes: Scopes, name: String, is_var: Bool, line: Int, shape: MaybeType) -> Scopes
  old = place_of(scopes, name)
  place = scopes.height
  if old >= scopes.floor
    twin = Var(name: name, is_var: is_var, used: false, line: line, shape: shape, first: NoFirst, hides: -2)
    return replace(scopes, place, twin) with height: place + 1
  v = Var(name: name, is_var: is_var, used: false, line: line, shape: shape, first: NoFirst, hides: old)
  return replace(scopes, place, v) with height: place + 1, visible: put(scopes.visible, name, place)

fn place_of(scopes: Scopes, name: String) -> Int
  return get(scopes.visible, name) as Int or -1

fn bind(s: State, name: String, line: Int, shape: MaybeType) -> State
  if place_of(s.scopes, name) < 0
    return declare(s, name, false, line, shape)
  return declare(err(s, line, name + " jest już zdefiniowane; nazwy się nie przesłaniają"), name, false, line, shape)

fn find_var(s: State, name: String) -> MaybeVar
  return var_at(s.scopes, place_of(s.scopes, name))

fn var_at(scopes: Scopes, place: Int) -> MaybeVar
  match get(scopes.vars, place)
    Int i => return at(scopes.all, i)
    NoKey => return NoVar

fn is_outside(s: State, name: String) -> Bool
  var place = place_of(s.scopes, name)
  while place >= s.lambda.outside
    if place < 0
      return false
    v = var_at(s.scopes, place) as Var or return false
    place = v.hides
  return place >= 0

fn mark_used(s: State, name: String) -> State
  match find_var(s, name)
    Var v =>
      if v.used
        return s
      return change(s, name, v with used: true)
    NoVar => return s

fn set_first(s: State, name: String, first: MaybeFirst) -> State
  match find_var(s, name)
    Var v => return change(s, name, v with first: first)
    NoVar => return s

fn set_shape(s: State, name: String, shape: MaybeType) -> State
  match find_var(s, name)
    Var v => return change(s, name, v with shape: shape)
    NoVar => return s

fn change(s: State, name: String, v: Var) -> State
  return s with scopes: replace(s.scopes, place_of(s.scopes, name), v)

fn replace(scopes: Scopes, place: Int, v: Var) -> Scopes
  return scopes with vars: put(scopes.vars, place, len(scopes.all)), all: scopes.all + [v]

fn local_shape(s: State, name: String) -> MaybeType
  var i = len(s.overlay) - 1
  while i >= 0
    x = at(s.overlay, i)
    if x.name == name
      return x.shape
    i = i - 1
  match find_var(s, name)
    Var v => return v.shape
    NoVar =>
      if has_key(s.env.variants, name)
        return names.named(name)
      return NoType
