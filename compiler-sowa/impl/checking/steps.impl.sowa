fn check_steps(s: State, steps: List<Stmt>) -> State
  floor = s.scopes.floor
  var out = open_scope(s)
  for step in steps
    out = check_step(out, step)
  return close_scope(out, floor)

fn check_step(s: State, step: Stmt) -> State
  match step
    SetStmt x => return check_set(s, x)
    ReturnStmt x =>
      match x.value
        Expr e => return check_result(want_result(check_expr(s, e), e), e, x.line)
        NoExpr => return check_empty_return(s, x.line)
    ExprStmt x => return check_ignored(check_expr(s, x.value), x)
    IfStmt x =>
      tested = want_bool(check_expr(s, x.cond), x.cond, "warunek if", x.line)
      out = check_steps(tested, x.then)
      match x.otherwise
        Body b => return check_steps(out, b.steps)
        NoBody => return out
    WhileStmt x => return check_steps(want_bool(check_expr(s, x.cond), x.cond, "warunek while", x.line), x.body)
    ForStmt x =>
      floor = s.scopes.floor
      var out = check_expr(s, x.list)
      shape = type_of(out, x.list)
      out = check_iterable(out, x.list, shape, x.line)
      out = bind(open_scope(out), x.name, x.line, elem_in(out.env, shape))
      return close_scope(check_steps(out, x.body), floor)
    MatchStmt x => return check_match(s, x)

fn check_set(s: State, x: SetStmt) -> State
  var out = check_no_result(check_expr(s, x.value), x)
  match find_var(out, x.name)
    Var v =>
      match v.shape
        TypeExpr t => out = want(out, x.value, t)
        NoType => out = out
    NoVar => out = out
  shape = local_type(out, x.value)
  if x.is_var
    return check_new_var(out, x, shape)
  match find_var(out, x.name)
    Var v =>
      if not v.is_var
        return err(out, x.line, x.name + " jest niezmienne, użyj var")
      return check_reassign(check_lost(mark_used(out, x.name), x.name, x.line), x, v, shape)
    NoVar => return declare(out, x.name, false, x.line, shape)

fn check_no_result(s: State, x: SetStmt) -> State
  match x.value.kind
    MethodCall m =>
      found = operation(s, m.object, m.name) as Operation or return s
      if not found.silent
        return s
      return err(s, x.line, found.cap + "." + m.name + " nie ma wyniku, więc nie ma czego przypisać do " + x.name)
    _ => return s

fn check_new_var(s: State, x: SetStmt, shape: MaybeType) -> State
  var out = s
  var known = shape
  match get(out.literals.grown, x.value.id)
    TypeExpr grown =>
      out = want(out, x.value, grown)
      known = grown
    NoKey => out = out
  if find_var(out, x.name) is Var
    out = err(out, x.line, x.name + " jest już zdefiniowane; nazwy się nie przesłaniają")
  out = declare(out, x.name, true, x.line, known)
  int = int_in(out, x.value)
  return set_first(out, x.name, First(id: x.value.id, int: int))

// `x = wartość` dla var: typ nie może się zmienić. Int i Money się mieszają, a zmienna z Int, do
// której trafia Money, ma odtąd typ Money. Tak samo elementy listy i słownika; `[]` i empty_map()
// dostają typ z pierwszej wartości, w której jest znany.
fn check_reassign(s: State, x: SetStmt, v: Var, shape: MaybeType) -> State
  old = v.shape as TypeExpr or return s
  new = shape as TypeExpr or return s
  old_base = base(s.env, old)
  new_base = base(s.env, new)
  if old_base == "" || new_base == ""
    return s
  start = x.name + " ma typ "
  end = ", a dostaje " + shown(s.env, new)
  if blend(s.env, old, new)
    // Zmienna z Int dzieliłaby dalej całkowicie.
    return err(s, x.line, start + shown(s.env, old) + end + to_real(s, old, x.value))
  if old_base == new_base && (is_open(s.env, old) || is_open(s.env, new))
    return s
  match clash(s.env, old, new), clash(s.env, new, old)
    Differs, Fits => return raise_type(s, x, v, old, new)
    Differs d, _ => return err(s, x.line, start + names.type_text(old) + end + mixed(d.want, d.have))
    _, _ =>
      if is_vague(s.env, old) && not is_vague(s.env, new)
        return raise_type(s, x, v, old, new)
      return s

fn raise_type(s: State, x: SetStmt, v: Var, old: TypeExpr, new: TypeExpr) -> State
  var out = s
  match v.first
    First f =>
      if blend(out.env, new, old)
        if out.literals.active
          out = out with literals: add_grown(out.literals, f.id, new)
        else if f.int != ""
          start = x.name + " ma typ " + shown(out.env, old) + ", a dostaje " + shown(out.env, new)
          out = err(out, x.line, start + "; zacznij od " + convert(out.env, new, f.int))
    NoFirst => out = out
  return set_shape(out, x.name, new)

fn add_grown(l: LiteralPass, id: Int, shape: TypeExpr) -> LiteralPass
  return l with grown: put(l.grown, id, shape)

// Lambda dostaje kopię zmiennych z zewnątrz, więc przypisanie do nich ginie po jej wykonaniu.
fn check_lost(s: State, name: String, line: Int) -> State
  if s.lambda.outside < 0 || not is_outside(s, name)
    return s
  owner = s.lambda.owner
  var hint = "wartość z lambdy oddaje `return`"
  if is_each(owner)
    hint = "napisz pętlę for"
  if owner == "transaction"
    hint = "wartość z transakcji oddaje jej wynik, czyli `return`"
  return err(s, line, name + " jest spoza lambdy " + owner + ", więc przypisanie w niej ginie; " + hint)

fn is_each(name: String) -> Bool
  return contains(["map", "filter", "sort_by", "group_by"], name)

fn check_empty_return(s: State, line: Int) -> State
  shape = s.result as TypeExpr or return s
  text = names.type_text(shape)
  first = trim(at(split(at(split(text, "|"), 0), "("), 0))
  prims = ["Int", "Float", "Money", "String", "Bool", "Date", "DateTime", "Bytes", "Html"]
  if contains(prims, first) || starts_with(first, "List<") || starts_with(first, "Map<")
    return err(s, line, "return bez wartości, a funkcja zwraca " + text + ": napisz return <wartość>")
  return s

// return w funkcji: wartość o znanym typie musi pasować do którejś możliwości wyniku.
fn check_result(s: State, e: Expr, line: Int) -> State
  shape = s.result as TypeExpr or return s
  if s.lambda.depth > 0
    return s
  problem = unhandled(s, e, shape, "return")
  if problem != ""
    return err(s, line, problem)
  found = misfit(s, shape, e)
  if found.have == ""
    return s
  return err(s, line, s.owner + " zwraca " + names.type_text(shape) + ", a return daje " + found.have + found.hint)

// Wartość bez miejsca, do którego trafia.
fn check_ignored(s: State, x: ExprStmt) -> State
  match x.value.kind
    Call c =>
      if not contains(["put", "drop_key", "replace_at"], c.name) || has_key(s.env.fns, c.name)
        return s
      // Z przyzwyczajenia: put(m, k, v) albo replace_at(xs, i, v) jako instrukcja nic nie zmienia.
      fix = put_fix(c)
      if c.name == "replace_at"
        return err(s, x.line, "replace_at nie zmienia listy, tylko zwraca nową: " + fix)
      return err(s, x.line, c.name + " nie zmienia słownika, tylko zwraca nowy: " + fix)
    MethodCall m =>
      found = operation(s, m.object, m.name) as Operation or return s
      if len(found.errors) == 0
        return s
      start = found.cap + "." + m.name + " może się nie udać, a wynik ginie: "
      return err(s, x.line, start + "napisz `try` przed wywołaniem albo obsłuż " + join(found.errors, ", "))
    _ => return s

fn put_fix(c: Call) -> String
  if len(c.args) > 0
    match at(c.args, 0).value.kind
      Ident i => return "napisz " + i.name + " = " + c.name + "(" + i.name + ", …)"
      _ => return "wynik trzeba przypisać"
  return "wynik trzeba przypisać"

// for działa na liście. Słownik i bajty mają na to własne funkcje.
fn check_iterable(s: State, e: Expr, shape: MaybeType, line: Int) -> State
  problem = unhandled(s, e, NoType, "for")
  if problem != ""
    return err(s, line, problem)
  known = shape as TypeExpr or return s
  match base(s.env, known)
    "" => return s
    "List" => return s
    "Map" => return err(s, line, "for działa na liście, a dostaje Map; po kluczach słownika idzie `for k in keys(m)`")
    "Bytes" => return err(s, line, "for działa na liście, a dostaje Bytes; bajt o numerze i daje at(b, i)")
    "String" => return err(s, line, "for działa na liście, a dostaje String; znaki tekstu daje chars(s)")
    _ => return err(s, line, "for działa na liście, a dostaje " + base(s.env, known))

// ---------- match ----------

fn check_match(s: State, x: MatchStmt) -> State
  floor = s.scopes.floor
  var out = s
  for e in x.subjects
    out = check_expr(out, e)
  var shapes = []
  for e in x.subjects
    shapes = shapes + [local_type(out, e)]
    if e.kind is FieldOf
      out = out with matched: out.matched + [names.expr_text(e)]
  for arm in x.arms
    out = open_scope(out)
    var i = 0
    for p in arm.patterns
      var shape = NoType
      if i < len(shapes)
        shape = at(shapes, i)
      out = check_pattern(out, p, shape, arm.line)
      i = i + 1
    out = close_scope(check_steps(out, arm.body), floor)
  if len(x.subjects) != 1
    return out
  return check_coverage(out, at(x.subjects, 0), x.arms, x.line)

// Wzorzec dostaje typ podmiotu: `x` cały, `[a, b]` element listy, `Wariant v` sam wariant.
fn check_pattern(s: State, p: Pattern, shape: MaybeType, line: Int) -> State
  match p
    AnyPattern => return s
    TextPattern => return s
    BindPattern b => return bind(s, b.name, line, shape)
    ListPattern l =>
      item = elem_in(s.env, shape)
      var out = s
      for x in l.items
        out = check_pattern(out, x, item, line)
      return out
    NamePattern n =>
      var out = s
      if not has_key(out.env.variants, n.name) && not names.is_type(out.env, n.name)
        out = err(out, line, "nieznany wariant albo typ " + n.name + dir_hint(out.env, n.name))
      match n.bind
        Named b => return bind(out, b.name, line, named_part(out.env, shape, n.name))
        NoName => return out

// `List xs` i `Map m` biorą typ elementów z typu podmiotu.
fn named_part(env: names.Env, shape: MaybeType, name: String) -> TypeExpr
  known = shape as TypeExpr or return names.named(name)
  for x in flat(env, known)
    match x
      NamedType t =>
        if t.name == name && len(t.args) > 0
          return x
      UnionType => _ = x
  return names.named(name)

// match po wyniku funkcji albo zmiennej o znanym typie: każdy liść typu musi mieć gałąź (albo `_`).
fn check_coverage(s: State, subject: Expr, arms: List<Arm>, line: Int) -> State
  shape = type_of(s, subject) as TypeExpr or return s
  leaves = names.leaves(s.env, shape)
  // Wartości jednego typu prostego gałęzie dzielą warunkami i stałymi, a tego się tu nie liczy.
  if len(leaves) == 1 && plain(s.env, at(leaves, 0)) != ""
    return s
  var covered = empty_map()
  var bases = []
  for arm in arms
    if len(arm.patterns) == 0
      return s
    match at(arm.patterns, 0)
      AnyPattern => return s
      BindPattern => return s
      NamePattern n =>
        covered = put(covered, n.name, true)
        for leaf in names.leaves(s.env, names.named(n.name))
          covered = put(covered, leaf, true)
        bases = bases + [plain(s.env, n.name)]
      ListPattern => bases = bases + ["List"]
      TextPattern => bases = bases + ["String"]
  var missing = []
  for leaf in leaves
    kind = plain(s.env, leaf)
    hit = has_key(covered, leaf) || (kind != "" && (has_key(covered, kind) || (kind == leaf && contains(bases, kind))))
    if not hit
      missing = missing + [leaf]
  if len(missing) == 0
    return s
  return err(s, line, "match nie obsługuje: " + join(missing, ", ") + " (dodaj gałęzie albo `_`)")

// Podstawa typu prostego, listy albo słownika, a dla innych pusty tekst.
fn plain(env: names.Env, name: String) -> String
  kind = base(env, names.named(name))
  if names.is_prim(kind) || kind == "List" || kind == "Map"
    return kind
  return ""

// ---------- wyrażenia ----------

fn check_exprs(s: State, items: List<Expr>) -> State
  var out = s
  for x in items
    out = check_expr(out, x)
  return out

fn check_expr(s: State, e: Expr) -> State
  match e.kind
    Ident i => return check_name(s, e, i.name)
    HtmlLit h =>
      var out = s
      for part in h.parts
        match part
          HtmlValue v => out = check_expr(out, v.value)
          HtmlText => out = out
      return out
    ListLit l => return mix(want_same(check_exprs(s, l.items), l.items), e, "lista", l.items)
    Call c => return check_call(s, e, c)
    MethodCall m => return check_method(s, e, m)
    FieldOf f => return check_cap_field(check_cap_or_expr(s, f.object), f, e.line)
    NotOp n => return want_bool(check_expr(s, n.value), n.value, "argument !", e.line)
    Negate n => return check_negate(check_expr(s, n.value), n.value, e.line)
    Binary b => return check_binary(s, e, b)
    IsType i => return check_shape(check_expr(s, i.value), i.shape)
    AsType a => return check_as(s, e, a)
    WithFields w => return check_with(s, e, w)
    Lambda => return check_lambda(s, "", e, NoType)
    TryOp t =>
      out = check_expr(s, t.value)
      if out.lambda.each == ""
        return check_try(out, t.value, e.line)
      // Błąd oddany przez lambdę byłby elementem listy, a funkcja liczyłaby dalej.
      start = "`try` nie działa w lambdzie " + out.lambda.each
      return err(out, e.line, start + ", bo nie kończy funkcji; napisz pętlę for")
    _ => return s

fn check_name(s: State, e: Expr, name: String) -> State
  out = mark_used(s, name)
  cap = cap_in(type_of(out, e))
  if cap == ""
    return out
  start = name + " to uprawnienie (" + cap + "): "
  return err(out, e.line, start + "można tylko wywołać jego metodę albo przekazać je funkcji w parametrze")

// Miejsce, w którym może stać nazwa uprawnienia: przed metodą albo w argumencie, którego parametr nim jest.
// Wszędzie indziej uprawnienie dostałoby drugą nazwę i nie byłoby widać, dokąd idzie.
fn check_cap_or_expr(s: State, e: Expr) -> State
  match e.kind
    Ident i => return mark_used(s, i.name)
    _ => return check_expr(s, e)

fn check_negate(s: State, value: Expr, line: Int) -> State
  kind = kind_of(s, value)
  if kind == "" || is_num(kind)
    return s
  return err(s, line, "minus działa na liczbach, a dostaje " + kind)

fn check_cap_field(s: State, f: FieldOf, line: Int) -> State
  cap = cap_in(type_of(s, f.object))
  if cap == ""
    return s
  object = names.expr_text(f.object)
  if contains(names.cap_methods(cap), f.name)
    start = f.name + " to metoda " + cap + ", a wywołanie ma nawiasy: "
    return err(s, line, start + object + "." + f.name + "()")
  return err(s, line, object + " (" + cap + ") nie ma pola " + f.name)

fn check_binary(s: State, e: Expr, b: Binary) -> State
  sides = [b.left, b.right]
  var out = want_same(check_exprs(s, sides), sides)
  if b.op == "==" || b.op == "!="
    for side in sides
      name = lone_variant(out, side)
      if name != ""
        out = err(out, e.line, name + " ma dane; porównanie z nim to `is " + name + "`")
  out = check_operator(out, b, e.line)
  if b.op == "+" && kind_of(out, b.left) == "List" && kind_of(out, b.right) == "List"
    return mix(out, e, "+", sides)
  return out

// Nazwa wariantu z danymi, który stoi bez nich.
fn lone_variant(s: State, e: Expr) -> String
  i = e.kind as Ident or return ""
  if find_var(s, i.name) is NoVar && names.variant_fields(s.env, i.name) is not NoKey
    return i.name
  return ""

fn check_shape(s: State, shape: TypeExpr) -> State
  if s.literals.active
    return check_conds(s, shape)
  return type_known(s, shape)

fn check_as(s: State, e: Expr, a: AsType) -> State
  var out = want(check_expr(s, a.value), a.value, a.shape)
  have = kind_of(out, a.value)
  to = base(out.env, a.shape)
  hint = never_as(have, to)
  if hint != ""
    out = err(out, e.line, have + " nigdy nie jest " + to + "; " + hint)
  if have == "String"
    out = check_json_key(out, a.shape, e.line)
  out = check_shape(out, a.shape)
  match a.alt
    ValueAlt v => return check_or(want(check_expr(out, v.value), v.value, a.shape), v.value, a.shape, e.line)
    ReturnAlt r =>
      match r.value
        Expr x => return check_result(want_result(check_expr(out, x), x), x, e.line)
        NoExpr => return out
    BlockAlt b => return check_steps(out, b.steps)
    NoAlt => return out

// W JSON-ie klucz jest tekstem, więc słownik z innym kluczem nigdy by nie wyszedł.
fn check_json_key(s: State, shape: TypeExpr, line: Int) -> State
  found = entry(s.env, shape) as Entry or return s
  key = base(s.env, found.key)
  if key == "" || key == "String"
    return s
  return err(s, line, "String nigdy nie jest słownikiem z kluczem " + key + "; w JSON-ie kluczem może być tylko String")

// `as Float or n` daje Float, ale elementów listy ani słownika `or` nie zamienia.
fn check_or(s: State, value: Expr, shape: TypeExpr, line: Int) -> State
  have = type_of(s, value) as TypeExpr or return s
  if base(s.env, have) == "Int" || not blend(s.env, shape, have)
    return s
  start = "po `or` stoi " + names.type_text(have) + ", a ma być " + names.type_text(shape)
  return err(s, line, start + to_real(s, shape, value))

fn check_with(s: State, e: Expr, w: WithFields) -> State
  var out = check_expr(s, w.value)
  owner = type_of(out, w.value)
  for x in w.fields
    out = check_expr(out, x.value)
    match owner
      TypeExpr t =>
        match field_type(out.env, t, x.name)
          TypeExpr want_shape => out = want(out, x.value, want_shape)
          NoType => out = out
      NoType => out = out
  return check_fields(out, kind_of(out, w.value), w.fields, e.line)

// Argument funkcji albo metody name: lambda z parametrem typu item albo zwykłe wyrażenie.
fn check_lambda(s: State, name: String, e: Expr, item: MaybeType) -> State
  match e.kind
    Lambda l =>
      floor = s.scopes.floor
      outer = s.lambda
      inside = InLambda(depth: outer.depth + 1, each: each_name(name), owner: name, outside: s.scopes.height)
      start = bind(open_scope(s), l.param, e.line, item) with lambda: inside
      return close_scope((lambda_body(start, l.body) with lambda: outer), floor)
    _ => return check_expr(s, e)

fn lambda_body(s: State, body: LambdaBody) -> State
  match body
    ExprBody b => return check_expr(s, b.value)
    BlockBody b => return check_steps(s, b.steps)

fn each_name(name: String) -> String
  if is_each(name)
    return name
  return ""

fn check_call(s: State, e: Expr, c: Call) -> State
  // Lambda w sort_by(lista, x => ...) dostaje element listy.
  item = first_item(s, c)
  params = call_params(s.env, c.name)
  var out = s
  var place = 0
  for a in c.args
    if takes_cap(params, a, place)
      out = check_cap_or_expr(out, a.value)
    else
      out = check_lambda(out, c.name, a.value, item)
    if a.name == NoName
      place = place + 1
  out = check_constructor(want_args(out, c.name, c.args), c.name, c.args, e.line)
  match names.find_fn(out.env, c.name)
    names.FnEntry f => return check_function(out, f.decl, c.args, e.line)
    NoKey => out = out
  // Typ może się nazywać jak funkcja wbudowana: wtedy obowiązują obie grupy reguł.
  if is_record(out.env, c.name)
    out = check_fields(out, c.name, named_args(c.args), e.line)
  if c.name == "run_main"
    return check_run_main(out, c.args, e.line)
  return check_builtin(out, e, c.name, c.args)

fn call_params(env: names.Env, name: String) -> List<Param>
  match names.find_fn(env, name)
    names.FnEntry f => return f.decl.params
    NoKey => return []

fn takes_cap(params: List<Param>, arg: Arg, place: Int) -> Bool
  match param_for(params, arg, place)
    Param p => return cap_of(p.shape) != ""
    NoParam => return false

fn first_item(s: State, c: Call) -> MaybeType
  if len(c.args) == 0 || has_key(s.env.fns, c.name)
    return NoType
  return elem_in(s.env, type_of(s, at(c.args, 0).value))

fn named_args(args: List<Arg>) -> List<WithField>
  var out = []
  for a in args
    match a.name
      Named n => out = out + [WithField(name: n.name, value: a.value)]
      NoName => out = out
  return out

fn check_method(s: State, e: Expr, m: MethodCall) -> State
  var out = check_cap_or_expr(s, m.object)
  owner = type_of(out, m.object)
  cap = cap_in(owner)
  serve = cap == "Server" && m.name == "serve"
  threads = cap == "Threads" && m.name == "map"
  item = method_item(out, m, owner, serve, threads)
  for a in m.args
    out = check_lambda(out, m.name, a.value, item)
  out = check_cap_method(out, m, cap, e.line)
  if threads
    out = check_threads(out, m, e.line)
  if serve
    out = check_serve(out, (item as TypeExpr or return out), m.args, e.line)
  if cap == "Mailer" && m.name == "send"
    out = check_mail(out, m.args, e.line)
  match operation(out, m.object, m.name)
    Operation found => out = check_method_args(out, m.name, found, m.args, e.line)
    NoOperation => out = out
  return check_list_method(out, kind_of(out, m.object), m, e.line)

// Parametr lambdy: Db w transaction, żądanie w serve, element listy w map i filter.
fn method_item(s: State, m: MethodCall, owner: MaybeType, serve: Bool, threads: Bool) -> MaybeType
  if threads && len(m.args) == 0
    return NoType
  if threads
    return elem_in(s.env, type_of(s, at(m.args, 0).value))
  if m.name == "transaction"
    return names.named("Db")
  if serve
    // Własny rekord Request zastępuje wbudowany HttpRequest.
    if is_record(s.env, "Request")
      return names.named("Request")
    return names.named("HttpRequest")
  if m.name == "map" || m.name == "filter"
    return elem_in(s.env, owner)
  return NoType

// threads.map(lista, lambda). Lambda może pracować w kilku wątkach naraz, więc z uprawnień działa w niej tylko
// Http: kolejność zapisów w bazie, wypisanych wierszy albo wylosowanych liczb byłaby za każdym razem inna.
fn check_threads(s: State, m: MethodCall, line: Int) -> State
  usage = "Threads.map bierze listę i lambdę: threads.map(lista, x => …)"
  if len(m.types) > 0 || len(m.args) != 2 || len(m.args.filter(a => a.name is Named)) > 0
    return err(s, line, usage)
  list = at(m.args, 0).value
  lambda = at(m.args, 1).value
  if lambda.kind is not Lambda
    return err(s, line, usage)
  var out = s
  problem = unhandled(s, list, NoType, "Threads.map")
  have = kind_of(s, list)
  if problem != ""
    out = err(out, line, problem)
  else if have != "" && have != "List"
    out = err(out, line, "Threads.map bierze List, a dostaje " + have)
  for name in sort_by(keys(moves.expr_names(lambda)), n => n)
    cap = cap_named(s, name)
    if cap != "" && cap != "Http"
      start = "lambda w threads.map działa w kilku wątkach naraz, więc z uprawnień może używać tylko Http, a nie "
      out = err(out, line, start + name + " (" + cap + "); zrób to po threads.map")
  return out

fn cap_named(s: State, name: String) -> String
  match find_var(s, name)
    Var v => return cap_in(v.shape)
    NoVar => return ""

fn check_cap_method(s: State, m: MethodCall, cap: String, line: Int) -> State
  object = m.object.kind as Ident or return s
  methods = names.cap_methods(cap)
  if cap == "" || contains(methods, m.name)
    return s
  start = object.name + " (" + cap + ") nie ma metody " + m.name
  return err(s, line, start + "; dostępne: " + join(methods, ", "))

fn check_list_method(s: State, kind: String, m: MethodCall, line: Int) -> State
  methods = names.list_methods()
  if kind == "" || (kind == "List" && contains(methods, m.name))
    return s
  known = join(methods, ", ")
  if names.builtin_fn(m.name) is not NoKey || has_key(s.env.fns, m.name)
    var args = "x, …"
    if len(m.args) == 0
      args = "x"
    return err(s, line, kind + " nie ma metody " + m.name + "; to funkcja: " + m.name + "(" + args + ")")
  if kind == "List"
    return err(s, line, "lista nie ma metody " + m.name + "; dostępne: " + known)
  start = kind + " nie ma metody " + m.name
  return err(s, line, start + "; metody mają tylko listy (" + known + ") i uprawnienia")

// `as` nie przelicza wartości, więc przy tych parach zawsze wyszłoby to, co stoi po `or`. Podpowiedź, czego użyć.
fn never_as(have: String, to: String) -> String
  match have + " " + to
    "String Int" => return "liczbę z napisu daje parse_int(s)"
    "String Float" => return "liczbę z napisu daje parse_float(s)"
    "String Money" => return "kwotę z napisu daje parse_money(s)"
    "String Date" => return "datę z napisu daje parse_date(s)"
    "String DateTime" => return "datę z godziną czyta się przez `as` na rekord z takim polem"
    "String Bytes" => return "bajty z napisu daje to_bytes(s)"
    "Bytes String" => return "napis z bajtów daje to_text(b)"
    "Float Int" => return "liczbę całkowitą daje floor(x)"
    "Float Money" => return "kwotę daje to_money(x, 2)"
    "Money Float" => return "Float z kwoty daje to_float(x)"
    _ => return ""

// ---------- warunki typów ----------

fn check_conds(s: State, shape: TypeExpr) -> State
  match shape
    UnionType u =>
      var out = s
      for x in u.alts
        out = check_conds(out, x)
      return out
    NamedType t =>
      var out = s
      for x in t.args
        out = check_conds(out, x)
      match t.cond
        Cond c => out = check_cond(out, c, t)
        NoCond => out = out
      match t.fields
        Fields f => return check_field_conds(out, f.list)
        NoFields => return out

fn check_cond(s: State, c: Cond, t: NamedType) -> State
  floor = s.scopes.floor
  plain_type = NamedType(name: t.name, args: t.args, cond: NoCond, fields: NoFields, line: t.line)
  start = declare(open_scope(s), c.param, false, t.line, plain_type)
  return close_scope(check_expr(start, c.test), floor)

fn check_field_conds(s: State, fields: List<Field>) -> State
  floor = s.scopes.floor
  var out = open_scope(s)
  for x in fields
    out = declare(check_conds(out, x.shape), x.name, false, x.line, x.shape)
  return close_scope(out, floor)
