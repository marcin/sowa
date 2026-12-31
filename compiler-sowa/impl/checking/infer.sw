fn type_of(s: State, e: Expr) -> MaybeType
  match e.kind
    IntLit => return names.named(int_kind(s.literals, e.id))
    DecLit =>
      if s.literals.active && not has_key(s.literals.found.money, e.id)
        return names.named("Float")
      return names.named("Money")
    FloatLit => return names.named("Float")
    StrLit => return names.named("String")
    BoolLit => return names.named("Bool")
    NotOp => return names.named("Bool")
    IsType => return names.named("Bool")
    HtmlLit => return names.named("Html")
    ListLit l => return list_of(joined(s, l.items))
    Ident i => return local_shape(s, i.name)
    FieldOf f =>
      owner = type_of(s, f.object) as TypeExpr or return NoType
      return field_type(s.env, owner, f.name)
    Call c => return call_type(s, c)
    MethodCall m => return method_type(s, m)
    Binary b => return binary_type(s, b)
    Negate n => return type_of(s, n.value)
    AsType a => return a.shape
    WithFields w => return type_of(s, w.value)
    TryOp t => return try_type(s, t.value)
    Lambda => return NoType

fn int_kind(literals: LiteralPass, id: Int) -> String
  if literals.active && has_key(literals.found.int_float, id)
    return "Float"
  if literals.active && has_key(literals.found.int_money, id)
    return "Money"
  return "Int"

fn local_type(s: State, e: Expr) -> MaybeType
  shape = type_of(s, e)
  if cap_in(shape) != ""
    return NoType
  return shape

fn kind_of(s: State, e: Expr) -> String
  shape = type_of(s, e) as TypeExpr or return ""
  return base(s.env, shape)

fn lambda_type(s: State, lambda: Expr, item: MaybeType) -> MaybeType
  l = lambda.kind as Lambda or return NoType
  body = l.body as ExprBody or return NoType
  return type_of((s with overlay: s.overlay + [Local(name: l.param, shape: item)]), body.value)

// ---------- wywołania ----------

fn call_type(s: State, c: Call) -> MaybeType
  match names.find_fn(s.env, c.name)
    names.FnEntry f => return f.decl.result
    NoKey => return builtin_type(s, c)

fn builtin_type(s: State, c: Call) -> MaybeType
  if names.record_fields(s.env, c.name) is not NoKey || has_key(s.env.variants, c.name)
    return names.named(c.name)
  match c.name
    "run_main" => return names.named("ProgramResult")
    "len" => return names.named("Int")
    "floor" => return names.named("Int")
    "bit_and" => return names.named("Int")
    "bit_or" => return names.named("Int")
    "bit_xor" => return names.named("Int")
    "shift_left" => return names.named("Int")
    "shift_right" => return names.named("Int")
    "to_float" => return names.named("Float")
    "sqrt" => return names.named("Float")
    "to_money" => return names.named("Money")
    "round" => return number_type(s, arg_type(s, c, 0))
    "abs" => return number_type(s, arg_type(s, c, 0))
    "sum" => return number_type(s, elem_in(s.env, arg_type(s, c, 0)))
    "bytes" => return names.named("Bytes")
    "to_bytes" => return names.named("Bytes")
    "empty_map" => return names.named("Map")
    "drop_key" => return arg_type(s, c, 0)
    "has_key" => return names.named("Bool")
    "get" => return get_type(s, c)
    "put" => return put_type(s, c)
    "replace_at" => return replaced_type(s, c)
    "keys" =>
      found = entry_in(s.env, arg_type(s, c, 0)) as Entry or return names.named("List")
      return list_of(found.key)
    "values" =>
      found = entry_in(s.env, arg_type(s, c, 0)) as Entry or return names.named("List")
      return list_of(found.value)
    "group_by" => return groups_type(s, c)
    "segments" => return list_of(names.named("String"))
    "split" => return list_of(names.named("String"))
    "chars" => return list_of(names.named("String"))
    "at" =>
      items = arg_type(s, c, 0) as TypeExpr or return NoType
      if base(s.env, items) == "Bytes"
        return names.named("Int")
      return elem(s.env, items)
    "distinct" => return arg_type(s, c, 0)
    "sort_by" => return arg_type(s, c, 0)
    _ =>
      if gives_text(c.name)
        return names.named("String")
      if gives_bool(c.name)
        return names.named("Bool")
      // Funkcja z błędem w wyniku, np. parse_int.
      found = names.builtin_try(c.name) as names.BuiltinTry or return NoType
      return UnionType(alts: [names.named(found.result), names.named(found.error)])

fn gives_text(name: String) -> Bool
  texts = ["to_hex", "to_string", "to_json", "trim", "lower", "upper", "remove", "drop_prefix", "pad_left", "join", "char"]
  return contains(texts, name)

fn gives_bool(name: String) -> Bool
  return contains(["starts_with", "contains", "matches", "only_digits", "nip_checksum_ok", "valid_email"], name)

fn arg_type(s: State, c: Call, place: Int) -> MaybeType
  if place >= len(c.args)
    return NoType
  return type_of(s, at(c.args, place).value)

fn number_type(s: State, shape: MaybeType) -> MaybeType
  known = shape as TypeExpr or return NoType
  kind = base(s.env, known)
  if is_num(kind)
    return names.named(kind)
  return NoType

fn get_type(s: State, c: Call) -> MaybeType
  found = entry_in(s.env, arg_type(s, c, 0)) as Entry or return NoType
  match found.value
    UnionType u => return UnionType(alts: u.alts + [names.named("NoKey")])
    NamedType => return UnionType(alts: [found.value, names.named("NoKey")])

fn put_type(s: State, c: Call) -> MaybeType
  map = arg_type(s, c, 0) as TypeExpr or return NoType
  known = entry(s.env, map)
  // Słownik z empty_map() bierze typ z wpisów, a słownik z sygnatury już go ma.
  if known is Entry && not is_guessed(map)
    return map
  key = loose(s, (arg_type(s, c, 1) as TypeExpr or return NoType))
  value = loose(s, (arg_type(s, c, 2) as TypeExpr or return NoType))
  match known
    Entry old => return map_of(grow(s.env, old.key, key), grow(s.env, old.value, value))
    NoEntry => return map_of(key, value)

// Typ zgadnięty z literału rośnie z nowym elementem, a typ z sygnatury zostaje.
fn replaced_type(s: State, c: Call) -> MaybeType
  items = arg_type(s, c, 0) as TypeExpr or return NoType
  item = elem(s.env, items) as TypeExpr or return items
  if not is_guessed(items)
    return items
  value = loose(s, (arg_type(s, c, 2) as TypeExpr or return NoType))
  return list_of(grow(s.env, item, value))

fn groups_type(s: State, c: Call) -> MaybeType
  items = arg_type(s, c, 0) as TypeExpr or return NoType
  if len(c.args) < 2
    return names.named("Map")
  key = lambda_type(s, at(c.args, 1).value, elem(s.env, items)) as TypeExpr or return names.named("Map")
  return map_of(key, items)

fn method_type(s: State, m: MethodCall) -> MaybeType
  owner = type_of(s, m.object) as TypeExpr or return NoType
  cap = cap_of(owner)
  if cap == ""
    return list_method_type(s, m, owner)
  match cap + "." + m.name
    "Clock.now" => return names.named("DateTime")
    "Clock.today" => return names.named("Date")
    "Random.int" => return names.named("Int")
    "Random.choice" =>
      if len(m.args) == 0
        return NoType
      return elem_in(s.env, type_of(s, at(m.args, 0).value))
    "Db.get" => return row_type(m)
    "DbRead.get" => return row_type(m)
    "Db.all" => return rows_type(m)
    "DbRead.all" => return rows_type(m)
    "Threads.map" => return threads_type(s, m)
    "Mailer.send" => return UnionType(alts: [names.named("Sent"), names.named("MailError")])
    _ =>
      found = names.io_method(cap, m.name) as names.IoMethod or return NoType
      if len(found.result) == 0
        return NoType
      if len(found.result) == 1
        return io_type(at(found.result, 0))
      return UnionType(alts: found.result.map(x => io_type(x)))

fn threads_type(s: State, m: MethodCall) -> MaybeType
  if len(m.args) < 2
    return names.named("List")
  return list_of(lambda_type(s, at(m.args, 1).value, elem_in(s.env, type_of(s, at(m.args, 0).value))))

fn list_method_type(s: State, m: MethodCall, owner: TypeExpr) -> MaybeType
  if base(s.env, owner) != "List"
    return NoType
  if m.name == "filter" || m.name == "reverse"
    return owner
  if m.name != "map"
    return NoType
  if len(m.args) == 0
    return names.named("List")
  return list_of(lambda_type(s, at(m.args, 0).value, elem(s.env, owner)))

fn row_type(m: MethodCall) -> MaybeType
  if len(m.types) == 0
    return NoType
  return UnionType(alts: [at(m.types, 0), names.named("NoRow")])

fn rows_type(m: MethodCall) -> MaybeType
  if len(m.types) == 0
    return NoType
  return list_of(at(m.types, 0))

fn io_type(name: String) -> TypeExpr
  if name == "List<String>"
    return list_of(names.named("String"))
  return names.named(name)

fn binary_type(s: State, b: Binary) -> MaybeType
  if contains(["==", "!=", "<", ">", "<=", ">=", "&&", "||"], b.op)
    return names.named("Bool")
  left = type_of(s, b.left) as TypeExpr or return NoType
  right = type_of(s, b.right) as TypeExpr or return NoType
  x = base(s.env, left)
  y = base(s.env, right)
  if is_num(x) && is_num(y)
    if x == y || y == "Int"
      return names.named(x)
    if x == "Int"
      return names.named(y)
    return NoType
  if b.op != "+" || x != y
    return NoType
  if x == "String" || x == "Bytes"
    return names.named(x)
  if x != "List"
    return NoType
  if elem(s.env, left) is NoType || blend(s.env, right, left)
    return right
  return left

// `try f(...)` daje pierwszy wariant wyniku: resztę, czyli błędy, zabiera try.
fn try_type(s: State, call: Expr) -> MaybeType
  shape = type_of(s, call) as TypeExpr or return NoType
  match shape
    NamedType => return shape
    UnionType u =>
      if not is_builtin_get(s, call)
        return at(u.alts, 0)
      // Wartość w słowniku też może być unią, więc z wyniku get znika tylko NoKey.
      if len(u.alts) == 2
        return at(u.alts, 0)
      return UnionType(alts: without_last(u.alts))

fn is_builtin_get(s: State, call: Expr) -> Bool
  match call.kind
    Call c => return c.name == "get" && not has_key(s.env.fns, "get")
    _ => return false

// ---------- typy zgadnięte z wartości ----------

fn types_of(s: State, items: List<Expr>) -> List<Typed>
  var seen = empty_map()
  var out = []
  for x in items
    match type_of(s, x)
      TypeExpr shape =>
        text = names.type_text(shape)
        if not has_key(seen, text)
          seen = put(seen, text, true)
          out = out + [Typed(shape: shape, source: x)]
      NoType => out = out
  return out

// Wspólny typ elementów listy zapisanej w kodzie. Bywa długa, a typów jest w niej kilka: każdy raz.
fn joined(s: State, items: List<Expr>) -> MaybeType
  found = types_of(s, items)
  if len(found) == 0
    return NoType
  if len(items) == 1
    return at(found, 0).shape
  var out = loose(s, at(found, 0).shape)
  for x in found
    out = grow(s.env, out, loose(s, x.shape))
  return out

// Bez warunków, a wariant to cała unia, w której go zapisano.
fn loose(s: State, shape: TypeExpr) -> TypeExpr
  match shape
    UnionType => return shape
    NamedType t =>
      match names.find_variant(s.env, t.name)
        names.VariantEntry v =>
          if v.line != 0
            home = get(s.homes, t.name) as String or return shape
            return names.named(home)
        NoKey => _ = t
      kind = base(s.env, shape)
      if kind == "" || kind == "List" || kind == "Map"
        return shape
      return names.named(kind)

// Wspólny typ dwóch zgadniętych: szerszy z nich, a gdy żaden nie obejmuje drugiego, unia.
fn grow(env: names.Env, a: TypeExpr, b: TypeExpr) -> TypeExpr
  if clash(env, a, b) == Fits
    return a
  if clash(env, b, a) == Fits
    return b
  return UnionType(alts: names.alts(a) + names.alts(b))

fn misfit(s: State, want: TypeExpr, e: Expr) -> Misfit
  have = type_of(s, e) as TypeExpr or return Misfit(have: "", hint: "")
  match clash(s.env, want, have)
    Fits => return Misfit(have: "", hint: "")
    Differs d => return Misfit(have: shown(s.env, have), hint: mixed(d.want, d.have))

fn to_real(s: State, real: TypeExpr, e: Expr) -> String
  int = int_in(s, e)
  if int == ""
    return "; Int zamienia " + convert(s.env, real, "n") + ", a stałą zapisuje się z kropką, np. 3.0"
  return "; napisz " + convert(s.env, real, int)

fn int_in(s: State, e: Expr) -> String
  match e.kind
    ListLit l =>
      for x in l.items
        found = int_in(s, x)
        if found != ""
          return found
      return ""
    _ =>
      if kind_of(s, e) == "Int"
        return names.expr_text(e)
      return ""

// ---------- błędy bez obsługi ----------

fn unhandled(s: State, e: Expr, want: MaybeType, what: String) -> String
  match e.kind
    Call c =>
      tries = has_key(s.env.fns, c.name) || names.builtin_try(c.name) is not NoKey
      return unhandled_call(s, e, want, what, tries)
    MethodCall m =>
      found = operation(s, m.object, m.name) as Operation or return unhandled_call(s, e, want, what, false)
      return unhandled_call(s, e, want, what, is_io(found.cap))
    FieldOf => return no_value(s, e, want, what)
    _ => return ""

fn is_io(cap: String) -> Bool
  return contains(["Terminal", "Files", "ExecutableFiles", "Window", "Speaker"], cap)

fn unhandled_call(s: State, e: Expr, want: MaybeType, what: String, tries: Bool) -> String
  shape = type_of(s, e) as TypeExpr or return ""
  leaves = names.leaves(s.env, shape)
  room = room_in(s.env, want)
  left = leaves.filter(x => has_key(s.env.variants, x) && not contains(room, x))
  if len(left) == 0 || len(leaves.filter(x => not has_key(s.env.variants, x))) == 0
    return ""
  value = names.type_text(at(names.alts(shape), 0))
  var how = ""
  if tries && s.lambda.each == ""
    how = "`try` przed wywołaniem, "
  start = what + " dostaje " + names.type_text(shape) + "; obsłuż " + join(left, ", ") + ": "
  return start + how + "`as " + value + " or …` albo `match`"

fn room_in(env: names.Env, want: MaybeType) -> List<String>
  match want
    TypeExpr t => return names.leaves(env, t)
    NoType => return []

// Pole, które może mieć NoValue albo NoField, w miejscu, w którym one się nie mieszczą. Pola, które ta sama
// funkcja sprawdza przez `is`, `==` albo `match`, to nie dotyczy: checker nie śledzi przebiegu programu.
fn no_value(s: State, e: Expr, want: MaybeType, what: String) -> String
  if len(s.body) == 0
    return ""
  shape = type_of(s, e) as TypeExpr or return ""
  leaves = names.leaves(s.env, shape)
  room = room_in(s.env, want)
  left = leaves.filter(x => is_none(x) && not contains(room, x))
  values = leaves.filter(x => not is_none(x))
  if len(left) == 0 || len(values) == 0
    return ""
  text = names.expr_text(e)
  if contains(s.matched, text) || is_tested(s.body, text)
    return ""
  start = what + " dostaje " + join(leaves, " | ") + " z " + text + "; obsłuż " + join(left, " i ")
  return start + ": `as " + at(values, 0) + " or …` albo `match`"

fn is_none(leaf: String) -> Bool
  return leaf == "NoValue" || leaf == "NoField"

fn is_tested(body: List<Stmt>, text: String) -> Bool
  for x in syntax.exprs(body)
    match x.kind
      IsType i =>
        if names.expr_text(i.value) == text
          return true
      Binary b =>
        if (b.op == "==" || b.op == "!=") && (names.expr_text(b.left) == text || names.expr_text(b.right) == text)
          return true
      _ => _ = x
  return false

fn operation(s: State, object: Expr, name: String) -> MaybeOperation
  cap = cap_in(type_of(s, object))
  if is_io(cap)
    found = names.io_method(cap, name) as names.IoMethod or return NoOperation
    if not contains(found.result, "FileSaved")
      return Operation(cap: cap, params: found.params, silent: len(found.result) == 0, errors: [])
    errors = found.result.filter(x => x != "FileSaved")
    return Operation(cap: cap, params: found.params, silent: false, errors: errors)
  if not starts_with(cap, "Db") || not contains(names.cap_methods(cap), name)
    return NoOperation
  params = names.db_method(name) as List<String> or return NoOperation
  return Operation(cap: cap, params: params, silent: name == "save" || name == "delete", errors: [])
