fn param_for(params: List<Param>, arg: Arg, place: Int) -> MaybeParam
  match arg.name
    Named n =>
      for p in params
        if p.name == n.name
          return p
      return NoParam
    NoName =>
      if place < len(params)
        return at(params, place)
      return NoParam

fn plural(count: Int, one: String, few: String, many: String) -> String
  if count == 1
    return "1 " + one
  tens = count % 100
  units = count % 10
  if units >= 2 && units <= 4 && not (tens >= 12 && tens <= 14)
    return to_string(count) + " " + few
  return to_string(count) + " " + many

fn arguments(count: Int) -> String
  return plural(count, "argument", "argumenty", "argumentów")

fn want_bool(s: State, e: Expr, what: String, line: Int) -> State
  kind = kind_of(s, e)
  if kind == "" || kind == "Bool"
    return s
  return err(s, line, what + " musi być Bool, a jest " + kind)

// ---------- operatory ----------

fn check_operator(s: State, b: Binary, line: Int) -> State
  if b.op == "&&" || b.op == "||"
    return check_bool_side(check_bool_side(s, b.op, b.left, line), b.op, b.right, line)
  if b.op != "==" && b.op != "!="
    for x in [b.left, b.right]
      problem = unhandled(s, x, NoType, b.op)
      if problem != ""
        return err(s, line, problem)
  left = kind_of(s, b.left)
  if left == ""
    return s
  right = kind_of(s, b.right)
  if right == "" || is_allowed(b.op, left, right)
    return s
  return err(s, line, b.op + " nie działa na " + left + " i " + right + mixed(left, right))

fn check_bool_side(s: State, op: String, x: Expr, line: Int) -> State
  kind = kind_of(s, x)
  if kind == "" || kind == "Bool"
    return s
  return err(s, line, op + " łączy wartości Bool, a dostaje " + kind)

fn is_allowed(op: String, left: String, right: String) -> Bool
  same = fits(left, right) || fits(right, left)
  match op
    "==" => return same
    "!=" => return same
    "+" => return same && (is_num(left) || contains(["String", "List", "Bytes"], left))
    "%" => return left == "Int" && right == "Int"
    _ =>
      if contains(["<", ">", "<=", ">="], op)
        return same && contains(["Int", "Money", "Float", "String", "Date", "DateTime"], left)
      return same && is_num(left)

// ---------- funkcje wbudowane ----------

fn check_builtin(s: State, e: Expr, name: String, args: List<Arg>) -> State
  known = names.builtin_fn(name) as names.BuiltinFn or return s
  if len(args.filter(a => a.name is Named)) > 0
    return err(s, e.line, name + " bierze argumenty po kolei, bez nazw")
  if len(args) != known.arity
    return err(s, e.line, name + " bierze " + arguments(known.arity) + ", a dostaje " + to_string(len(args)))
  // contains szuka w liście albo napisie, a join łączy listę: słownik i bajty padłyby dopiero w działaniu.
  if name == "contains" || name == "join"
    return check_search(s, name, kind_of(s, at(args, 0).value), e.line)
  wants = builtin_kinds(name)
  if len(wants) == 0
    return s
  var out = check_kinds(s, name, args, wants, e.line)
  if name == "group_by" || name == "sort_by"
    if at(args, 1).value.kind is not Lambda
      out = err(out, e.line, name + " bierze listę i lambdę: " + name + "(lista, x => klucz)")
  if name == "bytes" || name == "sum"
    out = check_numbers(out, name, at(args, 0).value, e.line)
  if name == "group_by"
    return check_group_key(out, args, e.line)
  if name == "replace_at"
    return check_replaced(out, e, args)
  if at(wants, 0) != ["Map"] || len(args) < 2
    return out
  return check_entry(out, e, name, args)

fn check_search(s: State, name: String, have: String, line: Int) -> State
  match name + " " + have
    "contains Map" =>
      return err(s, line, "contains bierze List albo String, a dostaje Map; czy klucz jest w słowniku, sprawdza has_key(m, k)")
    "contains Bytes" =>
      return err(s, line, "contains bierze List albo String, a dostaje Bytes; bajt o numerze i daje at(b, i)")
    "join Map" =>
      return err(s, line, "join bierze List, a dostaje Map; join działa tylko na liście; listę daje keys(m) albo values(m)")
    "join Bytes" =>
      return err(s, line, "join bierze List, a dostaje Bytes; join działa tylko na liście; tekst z bajtów daje to_text(b)")
    _ => return s

// Dozwolone podstawy typów kolejnych argumentów.
fn builtin_kinds(name: String) -> List<List<String>>
  if contains(["parse_float", "parse_date", "to_bytes"], name)
    return [["String"]]
  if contains(["to_float", "floor", "abs"], name)
    return [["Int", "Money", "Float"]]
  if contains(["get", "put", "drop_key", "has_key", "keys", "values"], name)
    return [["Map"]]
  if contains(["group_by", "sort_by", "bytes", "sum", "distinct"], name)
    return [["List"]]
  if contains(["bit_and", "bit_or", "bit_xor", "shift_left", "shift_right"], name)
    return [["Int"], ["Int"]]
  match name
    "round" => return [["Int", "Money", "Float"], ["Int"]]
    "to_money" => return [["Int", "Float"], ["Int"]]
    "sqrt" => return [["Int", "Float"]]
    "to_text" => return [["Bytes"]]
    "to_hex" => return [["Bytes"]]
    "len" => return [["String", "List", "Map", "Bytes"]]
    "at" => return [["List", "Bytes"], ["Int"]]
    "replace_at" => return [["List", "Bytes"], ["Int"]]
    _ => return []

fn check_kinds(s: State, name: String, args: List<Arg>, wants: List<List<String>>, line: Int) -> State
  var out = s
  var i = 0
  while i < len(args) && i < len(wants)
    value = at(args, i).value
    allowed = at(wants, i)
    problem = unhandled(out, value, NoType, name)
    if problem != ""
      out = err(out, line, problem)
    else
      have = kind_of(out, value)
      if have != "" && not contains(allowed, have)
        text = name + " bierze " + join(allowed, " albo ") + ", a dostaje " + have
        out = err(out, line, text + kind_hint(name, have))
    i = i + 1
  return out

fn kind_hint(name: String, have: String) -> String
  match name + " " + have
    "to_money Money" => return "; to już jest kwota, a zaokrągla ją round(kwota, miejsca)"
    "bytes String" => return "; bajty z tekstu robi to_bytes(s)"
    "sqrt Money" => return "; pierwiastek z kwoty liczy sqrt(to_float(kwota))"
    _ => return ""

fn check_numbers(s: State, name: String, items: Expr, line: Int) -> State
  shape = type_of(s, items) as TypeExpr or return s
  item = elem(s.env, shape) as TypeExpr or return s
  kind = base(s.env, item)
  if kind == "" || kind == "Int" || (name == "sum" && is_num(kind))
    return s
  var what = "Int od 0 do 255"
  if name == "sum"
    what = "liczb"
  return err(s, line, name + " bierze listę " + what + ", a dostaje " + names.type_text(shape) + " (element " + kind + ")")

fn check_group_key(s: State, args: List<Arg>, line: Int) -> State
  item = elem_in(s.env, type_of(s, at(args, 0).value))
  key = lambda_type(s, at(args, 1).value, item) as TypeExpr or return s
  bad = bad_key(s.env, key)
  if bad == ""
    return s
  return err(s, line, "group_by: " + bad + " nie może być kluczem słownika")

// Klucz i wartość muszą pasować do typu słownika.
fn check_entry(s: State, e: Expr, name: String, args: List<Arg>) -> State
  map = type_of(s, at(args, 0).value)
  known = entry_in(s.env, map) as Entry or return check_new_key(s, name, at(args, 1).value, e.line)
  // Typ słownika z empty_map() rośnie z wpisami, więc błędem jest tylko to, czego nie łączy żadna unia
  // z sygnatury: klucz innego typu prostego albo kwota obok Float.
  guessed = is_guessed(map as TypeExpr or known.key)
  out = check_key(s, name, known.key, at(args, 1).value, guessed, e.line)
  if len(args) < 3
    return out
  return check_value(out, e, "put: wartość słownika", known.value, args, guessed)

// Nowy element musi pasować do typu listy, a w bajtach być liczbą.
fn check_replaced(s: State, e: Expr, args: List<Arg>) -> State
  items = type_of(s, at(args, 0).value) as TypeExpr or return s
  if base(s.env, items) == "Bytes"
    return check_item(s, e, "replace_at: bajt", names.named("Int"), args)
  item = elem(s.env, items) as TypeExpr or return s
  if is_guessed(items)
    return check_value(s, e, "replace_at: element listy", item, args, true)
  return check_item(s, e, "replace_at: element listy", item, args)

fn check_item(s: State, e: Expr, what: String, want: TypeExpr, args: List<Arg>) -> State
  problem = unhandled(s, at(args, 2).value, want, "replace_at")
  if problem != ""
    return err(s, e.line, problem)
  return check_value(s, e, what, want, args, false)

// Wartość, która trafia do słownika albo listy na miejsce typu want. guessed: typ jest zgadnięty z wartości
// i rośnie razem z nimi.
fn check_value(s: State, e: Expr, what: String, want: TypeExpr, args: List<Arg>, guessed: Bool) -> State
  out = mix_value(s, e, what, want, args, guessed)
  found = misfit(out, want, at(args, 2).value)
  if found.have == "" || (guessed && found.hint == "")
    return out
  return err(out, e.line, what + " ma typ " + names.type_text(want) + ", a dostaje " + found.have + found.hint)

fn check_new_key(s: State, name: String, key: Expr, line: Int) -> State
  shape = type_of(s, key) as TypeExpr or return s
  bad = bad_key(s.env, shape)
  if bad == ""
    return s
  return err(s, line, name + ": " + bad + " nie może być kluczem słownika")

fn mix_value(s: State, e: Expr, what: String, want: TypeExpr, args: List<Arg>, guessed: Bool) -> State
  if s.literals.active
    return s
  value = at(args, 2).value
  have = type_of(s, value) as TypeExpr or return s
  start = what + " ma typ " + shown(s.env, want) + ", a dostaje " + shown(s.env, have)
  if blend(s.env, want, have)
    return s with mixes: s.mixes + [Mix(id: e.id, diag: diag(s.path, e.line, start + to_real(s, want, value)))]
  if guessed && blend(s.env, have, want)
    hint = to_real(s, have, at(args, 0).value)
    return s with mixes: s.mixes + [Mix(id: e.id, diag: diag(s.path, e.line, start + hint))]
  return s

fn check_key(s: State, name: String, want: TypeExpr, value: Expr, guessed: Bool, line: Int) -> State
  found = misfit(s, want, value)
  if found.have == ""
    return s
  if guessed && found.hint == "" && (is_open(s.env, want) || is_open_value(s, value))
    return s
  return err(s, line, name + ": klucz słownika ma typ " + names.type_text(want) + ", a dostaje " + found.have + found.hint)

fn is_open_value(s: State, value: Expr) -> Bool
  shape = type_of(s, value) as TypeExpr or return false
  return is_open(s.env, shape)

// Nazwy argumentów sprawdza generator JS.
fn check_run_main(s: State, args: List<Arg>, line: Int) -> State
  var out = s
  for a in args
    want = run_main_shape(a.name)
    match want
      TypeExpr t =>
        found = misfit(out, t, a.value)
        if found.have != ""
          start = "run_main ma parametr " + name_text(a.name) + ": " + names.type_text(t)
          out = err(out, line, start + ", a dostaje " + found.have + found.hint)
      NoType => out = out
  return out

fn name_text(name: MaybeName) -> String
  match name
    Named n => return n.name
    NoName => return ""

fn run_main_shape(name: MaybeName) -> MaybeType
  match name_text(name)
    "args" => return list_of(names.named("String"))
    "input" => return names.named("String")
    _ => return NoType

// ---------- funkcje i konstruktory ----------

fn check_function(s: State, callee: FnDecl, args: List<Arg>, line: Int) -> State
  return check_arg_types(check_caps(s, callee, args, line), callee, args, line)

fn check_arg_types(s: State, callee: FnDecl, args: List<Arg>, line: Int) -> State
  var out = s
  var place = 0
  for a in args
    match param_for(callee.params, a, place)
      Param p => out = check_arg(out, callee.name, p, a.value, line)
      NoParam => out = out
    if a.name == NoName
      place = place + 1
  return out

fn check_arg(s: State, callee: String, p: Param, value: Expr, line: Int) -> State
  problem = unhandled(s, value, p.shape, callee + ": parametr " + p.name)
  if problem != ""
    return err(s, line, problem)
  found = misfit(s, p.shape, value)
  if found.have == ""
    return s
  start = callee + " ma parametr " + p.name + ": " + names.type_text(p.shape)
  return err(s, line, start + ", a dostaje " + found.have + found.hint)

fn check_caps(s: State, callee: FnDecl, args: List<Arg>, line: Int) -> State
  var out = s
  var place = 0
  for a in args
    match param_for(callee.params, a, place)
      Param p =>
        want = cap_of(p.shape)
        if want != ""
          out = check_cap(out, callee.name, p.name, want, a.value, line)
      NoParam => out = out
    if a.name == NoName
      place = place + 1
  return out

fn check_cap(s: State, callee: String, param: String, want: String, value: Expr, line: Int) -> State
  have = param_type(s, value)
  if have == want || (have == "Db" && want == "DbRead")
    return s
  start = callee + " ma parametr " + param + ": " + want
  if have == ""
    return err(s, line, start + "; uprawnienie przekazuje się tylko przez nazwę parametru")
  return err(s, line, start + ", a dostaje " + have)

// Nazwa typu zmiennej, którą jest cały argument.
fn param_type(s: State, value: Expr) -> String
  name = value.kind as Ident or return ""
  found = find_var(s, name.name) as Var or return ""
  match found.shape
    NamedType t => return t.name
    _ => return ""

fn check_constructor(s: State, name: String, args: List<Arg>, line: Int) -> State
  if has_key(s.env.fns, name)
    return s
  fields = constructor_fields(s.env, name) as List<String> or return s
  given = args.filter(a => a.name is Named).map(a => name_text(a.name))
  if len(given) != len(args)
    return err(s, line, name + "(...) bierze pola po nazwie: " + join(fields, ", "))
  missing = fields.filter(x => not contains(given, x))
  extra = given.filter(x => not contains(fields, x))
  var out = s
  if len(missing) > 0
    out = err(out, line, name + ": brak pól " + join(missing, ", "))
  if len(extra) > 0
    out = err(out, line, name + " nie ma pól " + join(extra, ", "))
  return out

fn constructor_fields(env: names.Env, name: String) -> List<String> | NoKey
  match names.record_fields(env, name)
    List fields => return fields
    NoKey => return names.variant_fields(env, name)

fn check_fields(s: State, record: String, given: List<WithField>, line: Int) -> State
  known = fields_of(s.env, record) as Fields or return s
  var out = s
  for g in given
    found = known.list.filter(x => x.name == g.name)
    if len(found) == 0
      out = err(out, line, record + " nie ma pola " + g.name)
    else
      out = check_field(out, record + "." + g.name, at(found, 0).shape, g.value, line)
  return out

fn check_field(s: State, name: String, want: TypeExpr, value: Expr, line: Int) -> State
  problem = unhandled(s, value, want, "pole " + name)
  if problem != ""
    return err(s, line, problem)
  found = misfit(s, want, value)
  if found.have == ""
    return s
  return err(s, line, "pole " + name + " ma typ " + names.type_text(want) + ", a dostaje " + found.have + found.hint)

// ---------- metody uprawnień ----------

fn check_method_args(s: State, name: String, found: Operation, args: List<Arg>, line: Int) -> State
  method = found.cap + "." + name
  count = len(found.params)
  var out = s
  if len(args) != count
    out = err(out, line, method + " bierze " + arguments(count) + ", a dostaje " + to_string(len(args)))
  var given = []
  var place = 0
  var i = 0
  while i < len(args) && i < count
    a = at(args, i)
    var param = name_text(a.name)
    if a.name == NoName
      param = at(found.params, place)
      place = place + 1
    if contains(given, param)
      out = err(out, line, method + " dostaje dwa razy " + param + "; parametry: " + join(found.params, ", "))
    else if not contains(found.params, param)
      out = err(out, line, method + " nie ma parametru " + param + "; parametry: " + join(found.params, ", "))
    else
      given = given + [param]
      out = check_method_arg(out, method, param, a.value, line)
    i = i + 1
  return out

fn check_method_arg(s: State, method: String, param: String, value: Expr, line: Int) -> State
  if contains(["key", "value", "work"], param)
    return s
  var want = "String"
  if param == "bytes"
    want = "Bytes"
  if param == "pixels" || param == "samples"
    want = "List"
  if param == "code" || param == "width"
    want = "Int"
  problem = unhandled(s, value, NoType, method)
  if problem != ""
    return err(s, line, problem)
  have = kind_of(s, value)
  if have == "" || have == want
    return s
  return err(s, line, method + " bierze " + want + ", a dostaje " + have)

fn check_mail(s: State, args: List<Arg>, line: Int) -> State
  if len(args) != 3
    return err(s, line, "mail.send bierze 3 argumenty (to, subject, body), a dostał " + to_string(len(args)))
  params = ["to", "subject", "body"]
  var out = s
  var place = 0
  for a in args
    var param = name_text(a.name)
    if a.name == NoName
      param = at(params, place)
    place = place + 1
    if contains(params, param)
      out = check_mail_arg(out, param, a.value, line)
    else
      out = err(out, line, "mail.send nie ma parametru " + param)
  return out

fn check_mail_arg(s: State, param: String, value: Expr, line: Int) -> State
  var want = "String"
  if param == "body"
    want = "Html"
  have = kind_of(s, value)
  if have == "" || fits(want, have)
    return s
  return err(s, line, "mail.send: " + param + " ma typ " + want + ", a dostaje " + have)

// ---------- serwer ----------

fn check_serve(s: State, request: TypeExpr, args: List<Arg>, line: Int) -> State
  var out = s
  match names.find_type(s.env, "Request")
    names.TypeEntry t =>
      match t.decl.body
        RecordBody r =>
          for x in r.fields
            out = check_request_field(out, t.file.path, x)
        Rhs => out = out
    NoKey => out = out
  if len(args) == 0
    return out
  answer = lambda_type(out, at(args, 0).value, request) as TypeExpr or return out
  for leaf in names.leaves(out.env, answer)
    out = check_answer(out, leaf, line)
  return out

fn check_request_field(s: State, file: String, x: Field) -> State
  if x.name == "method"
    if names.leaves(s.env, x.shape) == names.leaves(s.env, names.named("Method"))
      return s
    return err_in(s, file, x.line, "serwer daje w Request.method Method, a pole ma typ " + names.type_text(x.shape))
  if not contains(["path", "query", "body"], x.name)
    return err_in(s, file, x.line, "serwer nie zna pola Request." + x.name + "; są method, path, query i body")
  if base(s.env, x.shape) == "String"
    return s
  start = "serwer daje w Request." + x.name + " String"
  return err_in(s, file, x.line, start + ", a pole ma typ " + names.type_text(x.shape))

// Nazwy odpowiedzi, które serwer umie wysłać.
fn responses() -> List<String>
  return ["Ok", "Created", "NoContent", "Redirect", "BadRequest", "NotFound", "InternalServerError", "BadGateway", "Unavailable"]

fn check_answer(s: State, leaf: String, line: Int) -> State
  name = own_name(leaf)
  if not contains(responses(), name)
    return err(s, line, "serwer nie zna odpowiedzi " + leaf + "; są " + join(responses(), ", "))
  found = names.find_variant(s.env, leaf) as names.VariantEntry or return s
  match name
    "Redirect" => return check_answer_fields(s, leaf, found, "to", "adres stoi w polu to")
    "NoContent" => return check_answer_fields(s, leaf, found, "", "ta odpowiedź nie ma treści")
    _ => return check_answer_fields(s, leaf, found, "body", "treść stoi w polu body")

fn check_answer_fields(s: State, leaf: String, found: names.VariantEntry, own: String, hint: String) -> State
  fields = list_fields(found.fields)
  var out = s
  for x in fields
    if x.name != own
      out = err_in(out, found.file, x.line, "serwer nie wysyła pola " + leaf + "." + x.name + "; " + hint)
  if own == "to" && len(fields.filter(x => x.name == "to")) == 0
    out = err_in(out, found.file, found.line, leaf + " musi mieć pole to, czyli adres")
  for x in fields
    if x.name == "body" && contains(names.leaves(out.env, x.shape), "Bytes")
      text = "serwer nie wysyła Bytes; " + leaf + ".body to Html, String albo wartość, która wychodzi jako JSON"
      out = err_in(out, found.file, x.line, text)
  return out

fn list_fields(fields: MaybeFields) -> List<Field>
  match fields
    Fields f => return f.list
    NoFields => return []

// ---------- try ----------

fn check_try(s: State, value: Expr, line: Int) -> State
  var errors = []
  for t in names.try_rest(s.env, value)
    errors = errors + names.leaves(s.env, t)
  match value.kind
    Call c =>
      if len(errors) == 0
        return s
      return check_try_room(s, c.name, errors, line)
    MethodCall m =>
      cap = cap_in(type_of(s, m.object))
      name = cap + "." + m.name
      if len(names.cap_try(cap, m.name)) == 0
        can = join(names.cap_tries(), ", ")
        return err(s, line, "`try` przed metodą stoi tylko przy " + can + ", a tu jest " + name)
      return check_try_room(s, name, errors, line)
    _ => return s

fn check_try_room(s: State, name: String, errors: List<String>, line: Int) -> State
  // Krok testu nie ma wyniku: błąd po try kończy go porażką.
  if s.owner == ""
    return s
  match s.result
    TypeExpr own =>
      mine = names.leaves(s.env, own)
      missing = errors.filter(x => not contains(mine, x))
      if len(missing) == 0
        return s
      return err(s, line, "try " + name + ": wynik " + s.owner + " nie obejmuje błędów " + join(missing, ", "))
    NoType =>
      start = "try " + name + ": funkcja " + s.owner
      return err(s, line, start + " nie ma w wyniku miejsca na błędy " + join(errors, ", "))
