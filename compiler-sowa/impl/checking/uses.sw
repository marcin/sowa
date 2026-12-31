// visible to nazwy zmiennych widoczne w tym miejscu, a own to te z najbliższego zakresu: gdy się skończy,
// przestają być widoczne. in_cond: warunek typu, in_test: krok testu, który może uruchomić run_main.
type Uses
  env: names.Env
  path: String
  visible: Map<String, Bool>
  own: List<String>
  in_cond: Bool
  in_test: Bool
  found: List<Diag>

fn no_uses(env: names.Env) -> Uses
  return Uses(env: env, path: "", visible: empty_map(), own: [], in_cond: false, in_test: false, found: [])

fn uses(env: names.Env) -> List<Diag>
  var s = no_uses(env)
  for t in env.type_list
    s = decl_uses(in_place(s, t.file.path, false), t.decl.body)
  for f in env.fn_list
    match f.imp
      names.FnSource i =>
        match i.decl.body
          Body b =>
            s = params_uses(in_place(s, i.file.path, false), i.decl.params, false)
            s = steps_uses(result_uses(s, i.decl.result), b.steps)
          NoBody => _ = i
      names.NoFn => _ = f
  return s.found

fn test_uses(project: load.Project, env: names.Env, given: List<String>) -> List<Diag>
  var s = no_uses(env)
  for f in env.fn_list
    s = source_uses(source_uses(s, f.spec, given), f.imp, given)
  for file in project.tests
    for item in file.items
      match item
        FnDecl d => s = fn_test_uses(s, file.path, d, given)
        TypeDecl => _ = item
    for t in file.tests
      s = steps_uses(all_visible(in_place(s, file.path, true), given), t.steps)
  var bad = []
  for d in project.docs
    for b in d.blocks
      match b.steps
        load.DocBody x =>
          s = steps_uses(all_visible(in_place(s, project.docs_dir + "/" + d.rel, true), given), x.steps)
        load.DocError e => bad = bad + [e.diag]
  return s.found + bad

fn source_uses(s: Uses, source: names.MaybeFn, given: List<String>) -> Uses
  match source
    names.FnSource f => return fn_test_uses(s, f.file.path, f.decl, given)
    names.NoFn => return s

fn fn_test_uses(s: Uses, path: String, d: FnDecl, given: List<String>) -> Uses
  var out = s
  for x in d.examples
    out = steps_uses(all_visible(in_place(out, path, true), given), x.steps)
  for p in d.properties
    out = all_visible(params_uses(in_place(out, path, false), d.params, true), given)
    out = expr_uses(out, p.test)
  return out

// ---------- zakresy nazw ----------

fn in_place(s: Uses, path: String, in_test: Bool) -> Uses
  return s with path: path, visible: empty_map(), own: [], in_test: in_test

fn show(s: Uses, name: String) -> Uses
  if is_visible(s, name)
    return s
  return s with visible: put(s.visible, name, true), own: s.own + [name]

fn all_visible(s: Uses, given: List<String>) -> Uses
  var out = s
  for name in given
    out = show(out, name)
  return out

fn is_visible(s: Uses, name: String) -> Bool
  return get(s.visible, name) as Bool or false

// Koniec zakresu; outer to nazwy z zakresu, do którego wracamy.
fn back_to(s: Uses, outer: List<String>) -> Uses
  var out = s
  for name in s.own
    out = out with visible: put(out.visible, name, false)
  return out with own: outer

fn told(s: Uses, line: Int, message: String) -> Uses
  return s with found: s.found + [diag(s.path, line, message)]

fn told_in_cond(s: Uses, line: Int, message: String) -> Uses
  if s.in_cond
    return told(s, line, "w warunku typu nie ma " + message)
  return s

// ---------- typy ----------

fn decl_uses(s: Uses, body: TypeBody) -> Uses
  match body
    RecordBody r => return fields_uses(s, r.fields)
    Rhs r =>
      var out = s
      for x in r.alts
        out = term_uses(out, x)
      return out

fn term_uses(s: Uses, term: TypeExpr) -> Uses
  match term
    UnionType => return s
    NamedType t =>
      if names.is_type(s.env, t.name)
        return type_uses(s, term)
      match t.fields
        Fields f => return fields_uses(s, f.list)
        NoFields => return s

fn fields_uses(s: Uses, fields: List<Field>) -> Uses
  var out = s
  for f in fields
    out = type_uses(out, f.shape)
  return out

// Warunek w typie parametru może odwoływać się do niego i do wcześniejszych. W property uprawnień nie ma.
fn params_uses(s: Uses, params: List<Param>, random: Bool) -> Uses
  var out = s
  for p in params
    if not random
      out = type_uses(show(out, p.name), p.shape)
    else if not has_cap_name(p.shape)
      out = show(type_uses(out, p.shape), p.name)
  return out

fn has_cap_name(shape: TypeExpr) -> Bool
  match shape
    NamedType t => return names.is_cap(t.name)
    UnionType => return false

fn result_uses(s: Uses, shape: MaybeType) -> Uses
  match shape
    TypeExpr t => return type_uses(s, t)
    NoType => return s

fn types_uses(s: Uses, shapes: List<TypeExpr>) -> Uses
  var out = s
  for x in shapes
    out = type_uses(out, x)
  return out

fn type_uses(s: Uses, shape: TypeExpr) -> Uses
  match shape
    UnionType u => return types_uses(s, u.alts)
    NamedType t =>
      var out = s
      if t.name == "List"
        if len(t.args) > 0
          out = type_uses(out, at(t.args, 0))
      else if not is_type_name(s.env, t.name)
        out = told(out, t.line, "nieznany typ " + t.name)
      else if len(t.args) > 0 && is_newer(t.name)
        out = types_uses(out, t.args)
      match t.cond
        NoCond => return out
        Cond c => return cond_uses(out, c)

fn cond_uses(s: Uses, cond: Cond) -> Uses
  outer = s.own
  was = s.in_cond
  inner = s with own: [], in_cond: true
  return back_to(expr_uses(show(inner, cond.param), cond.test), outer) with in_cond: was

fn is_type_name(env: names.Env, name: String) -> Bool
  return has_key(env.types, name) || has_key(env.variants, name) || names.is_builtin_type(name) || is_newer(name)

// Nazwy, których nie zna backend dla Buna. codegen.rs przyjmuje je wszystkie, nawet funkcje, w miejscu
// typu i tylko w nich zagląda do każdego argumentu.
fn is_newer(name: String) -> Bool
  return contains([
    "Float", "Map", "Bytes", "Files", "ExecutableFiles", "Window", "Speaker", "Threads", "FileError",
    "NoFile", "FileRefused", "FileSaved", "NoKey", "NotText", "NoValue", "NoField",
    "parse_date", "NotADate", "parse_float", "to_float", "to_money", "floor", "abs", "sqrt",
    "empty_map", "get", "put", "drop_key", "has_key", "keys", "values", "group_by",
    "bytes", "to_bytes", "to_text", "to_hex", "bit_and", "bit_or", "bit_xor", "shift_left", "shift_right",
    "replace_at"
  ], name)

// ---------- instrukcje ----------

fn block_uses(s: Uses, steps: List<Stmt>) -> Uses
  outer = s.own
  inner = s with own: []
  return back_to(steps_uses(inner, steps), outer)

fn steps_uses(s: Uses, steps: List<Stmt>) -> Uses
  var out = s
  for step in steps
    match step
      SetStmt x => out = show(expr_uses(out, x.value), x.name)
      ReturnStmt x => out = maybe_uses(out, x.value)
      ExprStmt x => out = expr_uses(out, x.value)
      WhileStmt x => out = block_uses(expr_uses(out, x.cond), x.body)
      IfStmt x =>
        out = block_uses(expr_uses(out, x.cond), x.then)
        match x.otherwise
          Body b => out = block_uses(out, b.steps)
          NoBody => _ = x
      ForStmt x =>
        out = expr_uses(out, x.list)
        outer = out.own
        out = out with own: []
        out = back_to(steps_uses(show(out, x.name), x.body), outer)
      MatchStmt x =>
        for e in x.subjects
          out = expr_uses(out, e)
        for arm in x.arms
          outer = out.own
          out = out with own: []
          out = patterns_uses(out, arm, len(x.subjects))
          out = back_to(steps_uses(out, arm.body), outer)
  return out

fn patterns_uses(s: Uses, arm: Arm, subjects: Int) -> Uses
  count = len(arm.patterns)
  if count == 1 && at(arm.patterns, 0) is AnyPattern
    return s
  var out = s
  if count != subjects
    out = told(out, arm.line, "gałąź ma " + to_string(count) + " wzorców, a match " + to_string(subjects) + " wartości")
  var i = 0
  while i < count && i < subjects
    out = pattern_uses(out, at(arm.patterns, i))
    i = i + 1
  return out

fn pattern_uses(s: Uses, pattern: Pattern) -> Uses
  match pattern
    BindPattern b => return show(s, b.name)
    ListPattern l =>
      var out = s
      for x in l.items
        out = pattern_uses(out, x)
      return out
    NamePattern p =>
      var out = s
      if not has_key(s.env.variants, p.name) && not names.is_type(s.env, p.name)
        out = told(out, 0, "nieznany wariant albo typ " + p.name + " we wzorcu")
      match p.bind
        Named n => return show(out, n.name)
        NoName => return out
    _ => return s

// ---------- wyrażenia ----------

fn maybe_uses(s: Uses, e: MaybeExpr) -> Uses
  match e
    Expr x => return expr_uses(s, x)
    NoExpr => return s

fn args_uses(s: Uses, args: List<Arg>) -> Uses
  var out = s
  for a in args
    out = expr_uses(out, a.value)
  return out

fn expr_uses(s: Uses, e: Expr) -> Uses
  match e.kind
    Ident i =>
      if is_visible(s, i.name) || has_key(s.env.variants, i.name)
        return s
      return told(s, e.line, "nieznana nazwa " + i.name + name_hint(s.env, i.name))
    Call c => return call_uses(s, c.name, c.args, e.line)
    MethodCall m =>
      out = expr_uses(told_in_cond(s, e.line, "wywołań metod"), m.object)
      return types_uses(args_uses(out, m.args), m.types)
    FieldOf f => return expr_uses(s, f.object)
    Binary b => return expr_uses(expr_uses(s, b.left), b.right)
    NotOp n => return expr_uses(s, n.value)
    Negate n => return expr_uses(s, n.value)
    IsType i => return type_uses(expr_uses(s, i.value), i.shape)
    AsType a => return alt_uses(type_uses(expr_uses(s, a.value), a.shape), a.alt, e.line)
    TryOp t => return try_uses(s, t.value, e.line)
    HtmlLit h =>
      var out = s
      for part in h.parts
        match part
          HtmlValue v => out = expr_uses(out, v.value)
          HtmlText => _ = part
      return out
    ListLit l =>
      var out = s
      for x in l.items
        out = expr_uses(out, x)
      return out
    WithFields w =>
      var out = expr_uses(s, w.value)
      for x in w.fields
        out = expr_uses(out, x.value)
      return out
    Lambda l =>
      outer = s.own
      inner = told_in_cond(s, e.line, "lambd") with own: []
      out = show(inner, l.param)
      match l.body
        ExprBody b => return back_to(expr_uses(out, b.value), outer)
        BlockBody b => return back_to(steps_uses(out, b.steps), outer)
    _ => return s

fn alt_uses(s: Uses, alt: MaybeAlt, line: Int) -> Uses
  match alt
    NoAlt => return s
    ValueAlt v => return expr_uses(told_in_cond(s, line, "`or`"), v.value)
    ReturnAlt r => return maybe_uses(told_in_cond(s, line, "`or`"), r.value)
    BlockAlt b => return block_uses(told_in_cond(s, line, "`or`"), b.steps)

// Warunki w typie błędu nie mogą odwoływać się do parametrów wołanej funkcji, więc sprawdza się je tutaj.
fn try_uses(s: Uses, value: Expr, line: Int) -> Uses
  if s.in_cond
    return told_in_cond(s, line, "`try`")
  rest = names.try_rest(s.env, value)
  if len(rest) > 0
    return expr_uses(types_uses(s, rest), value)
  match value.kind
    Call c =>
      before = len(s.found)
      out = expr_uses(s, value)
      // O nieznanej funkcji mówi już samo wywołanie.
      if len(out.found) == before
        return told(out, line, "`try`: wynik " + c.name + " nie ma wariantów błędu")
      return out
    _ => return told(s, line, "`try` stoi tylko przed wywołaniem funkcji albo metodą uprawnienia z błędami")

fn call_uses(s: Uses, name: String, args: List<Arg>, line: Int) -> Uses
  match names.find_fn(s.env, name)
    names.FnEntry f =>
      if s.in_cond
        return told(s, line, "warunek typu nie może wołać funkcji " + name + ": warunki są czyste i proste")
      return fn_call_uses(s, name, f.decl.params, args, line)
    NoKey => _ = name
  if names.record_fields(s.env, name) is not NoKey || names.variant_fields(s.env, name) is not NoKey
    return args_uses(s, args)
  if name == "run_main"
    return run_main_uses(s, args, line)
  if starts_with(name, load.rust_call())
    return args_uses(s, args)
  match names.builtin_fn(name)
    names.BuiltinFn b =>
      out = args_uses(s, args)
      if b.lambda
        return told_in_cond(out, line, name)
      return out
    NoKey => return told(s, line, "nieznana funkcja " + name + fn_hint(s.env, name))

fn fn_call_uses(s: Uses, name: String, params: List<Param>, args: List<Arg>, line: Int) -> Uses
  var out = s
  var filled = []
  var next = 0
  for a in args
    out = expr_uses(out, a.value)
    match a.name
      Named n =>
        place = param_place(params, n.name)
        if place < 0
          out = told(out, line, name + " nie ma parametru " + n.name)
        filled = filled + [place]
      NoName =>
        if next >= len(params)
          out = told(out, line, "za dużo argumentów dla " + name)
        filled = filled + [next]
        next = next + 1
  var i = 0
  for p in params
    if not contains(filled, i)
      out = told(out, line, "brak argumentu " + p.name + " dla " + name)
    i = i + 1
  return out

fn param_place(params: List<Param>, name: String) -> Int
  var i = 0
  while i < len(params)
    if at(params, i).name == name
      return i
    i = i + 1
  return -1

fn run_main_uses(s: Uses, args: List<Arg>, line: Int) -> Uses
  known = names.run_main_args().map(x => x.name)
  var out = s
  var given = []
  var good = true
  for a in args
    if good
      out = expr_uses(out, a.value)
      key = arg_name(a)
      good = contains(known, key) && not contains(given, key)
      given = given + [key]
  if not good
    message = "run_main bierze najwyżej args i input, z nazwami: run_main(args: [\"plik.txt\"], input: \"Marta\\n\")"
    out = told(out, line, message)
  if s.in_test
    return out
  return told(out, line, "run_main uruchamia program tylko w testach: w example, w bloku `test` i w bloku sowa w docs/")

fn arg_name(a: Arg) -> String
  match a.name
    Named n => return n.name
    NoName => return ""

// ---------- podpowiedzi ----------

fn name_hint(env: names.Env, name: String) -> String
  match name
    "break" => return "; nie ma break: przenieś pętlę do funkcji i wyjdź z niej przez return"
    "continue" => return "; nie ma continue: resztę pętli włóż pod if"
    "NaN" => return "; nie ma NaN ani nieskończoności"
    _ => return names.hint(name, keys(env.variants))

fn fn_hint(env: names.Env, name: String) -> String
  match name
    "print" => return write_hint()
    "println" => return write_hint()
    "float" => return "; Int zamienia to_float(n), a napis parse_float(s)"
    "int" => return "; Float na Int zamienia floor(x), a napis parse_int(s)"
    "str" => return "; napis z wartości robi to_string(x)"
    "Map" => return map_hint()
    "dict" => return map_hint()
    "HashMap" => return map_hint()
    _ => return names.hint(name, keys(env.fns) + keys(env.types) + keys(env.variants))

fn write_hint() -> String
  return "; tekst wypisuje terminal.write(…), a terminal: Terminal musi być parametrem funkcji"

fn map_hint() -> String
  return "; pusty słownik to empty_map()"
