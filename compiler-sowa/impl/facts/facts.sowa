fn prim(name: String) -> MaybePrim
  match name
    "Int" => return IntPrim
    "Money" => return MoneyPrim
    "Float" => return FloatPrim
    "String" => return StringPrim
    "Bool" => return BoolPrim
    "Html" => return HtmlPrim
    "Date" => return DatePrim
    "DateTime" => return DateTimePrim
    "Bytes" => return BytesPrim
    _ => return NoPrim

fn prim_number(p: Prim) -> Int
  match p
    IntPrim => return 0
    MoneyPrim => return 1
    FloatPrim => return 2
    StringPrim => return 3
    BoolPrim => return 4
    HtmlPrim => return 5
    DatePrim => return 6
    DateTimePrim => return 7
    BytesPrim => return 8

fn always_returns(steps: List<Stmt>) -> Bool
  return len(steps.filter(s => returns(s))) > 0

fn returns(s: Stmt) -> Bool
  match s
    ReturnStmt _ => return true
    IfStmt x =>
      match x.otherwise
        Body b => return always_returns(x.then) && always_returns(b.steps)
        NoBody => return false
    MatchStmt x => return len(x.arms) > 0 && len(x.arms.filter(a => not always_returns(a.body))) == 0
    _ => return false

fn hints(cond: Cond) -> Hints
  var h = Hints(min: NoFloat, min_open: false, max: NoFloat, max_open: false, length: NoInt, min_length: NoInt, max_length: NoInt,
    pattern: NoText, prefix: NoText, digits: false, email: false)
  for e in conjuncts(cond.test)
    h = add_hint(h, e, cond.param)
  return h

fn conjuncts(e: Expr) -> List<Expr>
  match e.kind
    Binary b =>
      if b.op == "&&"
        return conjuncts(b.left) + conjuncts(b.right)
      return [e]
    _ => return [e]

fn add_hint(h: Hints, e: Expr, param: String) -> Hints
  match e.kind
    Binary b =>
      match number(b.right)
        Float n =>
          if is_name(b.left, param)
            return add_limit(h, b.op, n)
          if is_length(b.left, param)
            return add_length(h, b.op, whole(n))
          return h
        NoFloat => return h
    Call c =>
      if len(c.args) == 0 || not is_name(at(c.args, 0).value, param)
        return h
      return add_call(h, c.name, second_text(c.args))
    _ => return h

fn add_limit(h: Hints, op: String, n: Float) -> Hints
  match op
    ">" => return h with min: n, min_open: true
    ">=" => return h with min: n
    "<" => return h with max: n, max_open: true
    "<=" => return h with max: n
    _ => return h

fn add_length(h: Hints, op: String, n: Int) -> Hints
  match op
    "==" => return h with length: n
    ">" => return h with min_length: n + 1
    ">=" => return h with min_length: n
    "<" => return h with max_length: n - 1
    "<=" => return h with max_length: n
    _ => return h

fn add_call(h: Hints, name: String, text: MaybeText) -> Hints
  match name, text
    "matches", String t => return h with pattern: t
    "starts_with", String t => return h with prefix: t
    "only_digits", _ => return h with digits: true
    "nip_checksum_ok", _ => return h with digits: true
    "valid_email", _ => return h with email: true
    _, _ => return h

fn is_name(e: Expr, name: String) -> Bool
  match e.kind
    Ident i => return i.name == name
    _ => return false

fn is_length(e: Expr, param: String) -> Bool
  match e.kind
    Call c => return c.name == "len" && len(c.args) == 1 && is_name(at(c.args, 0).value, param)
    _ => return false

fn second_text(args: List<Arg>) -> MaybeText
  if len(args) < 2
    return NoText
  match at(args, 1).value.kind
    StrLit s => return s.text
    _ => return NoText

fn number(e: Expr) -> MaybeFloat
  match e.kind
    Negate n =>
      match literal(n.value)
        Float x => return -x
        NoFloat => return NoFloat
    _ => return literal(e)

fn literal(e: Expr) -> MaybeFloat
  match e.kind
    IntLit i => return to_float(i.value)
    DecLit d => return parse_float(d.text) as Float or NoFloat
    FloatLit f => return parse_float(f.text) as Float or NoFloat
    _ => return NoFloat

// Bez części ułamkowej, w stronę zera.
fn whole(x: Float) -> Int
  if x < 0
    return -floor(-x)
  return floor(x)

fn max_safe() -> Int
  return 9007199254740991

fn public_files(dir: String, files: Files) -> List<PublicFile> | FileError
  return sort_by(try files_in(dir + "/", "", files), f => f.name)

// dir i url to ten sam katalog na dysku i w adresie, z ukośnikiem na końcu. Dowiązanie do katalogu
// stoi na liście bez ukośnika, ale daje się wypisać, i po tym widać, że to nie plik.
fn files_in(dir: String, url: String, files: Files) -> List<PublicFile> | FileError
  listed = try files.list(dir)
  var found = []
  for name in listed.filter(n => not starts_with(n, "."))
    if matches(name, ".*/")
      found = found + try files_in(dir + name, url + name, files)
    else if files.list(dir + name) is FileError
      found = found + [PublicFile(name: url + name, path: dir + name)]
  return found

fn copy_loop(cond: Expr, body: List<Stmt>, env: names.Env) -> MaybeCopyLoop
  match cond.kind
    Binary b =>
      if b.op != "<" || len(body) != 2
        return NoCopyLoop
      match b.left.kind, at(body, 0), at(body, 1)
        Ident i, SetStmt add, SetStmt step =>
          if add.is_var || step.is_var || step.name != i.name || add.name == i.name || not adds_one(step.value, i.name)
            return NoCopyLoop
          return copied(add, i.name, b.right, env)
        _, _, _ => return NoCopyLoop
    _ => return NoCopyLoop

// i + 1
fn adds_one(e: Expr, i: String) -> Bool
  match e.kind
    Binary b =>
      match b.right.kind
        IntLit n => return b.op == "+" && is_name(b.left, i) && n.value == 1
        _ => return false
    _ => return false

fn copied(add: SetStmt, i: String, end: Expr, env: names.Env) -> MaybeCopyLoop
  match add.value.kind
    Binary b =>
      if b.op != "+" || not is_name(b.left, add.name)
        return NoCopyLoop
      match b.right.kind
        ListLit l =>
          if len(l.items) != 1
            return NoCopyLoop
          return copied_item(add.name, i, b.left, true, at(l.items, 0), end, env)
        _ => return copied_item(add.name, i, b.left, false, b.right, end, env)
    _ => return NoCopyLoop

fn copied_item(out: String, i: String, old: Expr, list: Bool, item: Expr, end: Expr, env: names.Env) -> MaybeCopyLoop
  match item.kind
    Call c =>
      if c.name != "at" || own_fn(env, "at") || len(c.args) != 2 || len(c.args.filter(a => a.name is Named)) > 0
        return NoCopyLoop
      from = at(c.args, 0).value
      match from.kind
        Ident xs =>
          if is_name(at(c.args, 1).value, i) && xs.name != out && xs.name != i && steady(end, [out, i], env)
            return CopyLoop(out: out, index: i, old: old, list: list, from: from, xs: xs.name, end: end)
          return NoCopyLoop
        _ => return NoCopyLoop
    _ => return NoCopyLoop

fn own_fn(env: names.Env, name: String) -> Bool
  return has_key(env.fns, name)

// Liczba, która w pętli się nie zmienia: bez zmiennych z changing i bez wywołań innych niż len(zmienna).
fn steady(e: Expr, changing: List<String>, env: names.Env) -> Bool
  match e.kind
    IntLit _ => return true
    FieldOf f => return is_steady_name(f.object, changing)
    Call c =>
      if c.name != "len" || own_fn(env, "len") || len(c.args) != 1
        return false
      return at(c.args, 0).name is NoName && is_steady_name(at(c.args, 0).value, changing)
    Binary b => return (b.op == "+" || b.op == "-") && steady(b.left, changing, env) && steady(b.right, changing, env)
    _ => return is_steady_name(e, changing)

fn is_steady_name(e: Expr, changing: List<String>) -> Bool
  match e.kind
    Ident i => return not contains(changing, i.name)
    _ => return false
