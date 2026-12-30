fn type_text(shape: TypeExpr) -> String
  match shape
    UnionType u => return join(u.alts.map(t => type_text(t)), " | ")
    NamedType t =>
      var out = t.name
      if len(t.args) > 0
        out = out + "<" + join(t.args.map(a => type_text(a)), ", ") + ">"
      match t.fields
        Fields f => out = out + "(" + join(f.list.map(x => x.name + ": " + type_text(x.shape)), ", ") + ")"
        NoFields => out = out
      match t.cond
        Cond c =>
          if c.named
            return out + "(" + c.param + " => " + expr_text(c.test) + ")"
          return out + "(" + expr_text(c.test) + ")"
        NoCond => return out

fn signature(decl: FnDecl) -> String
  start = "fn " + decl.name + "(" + join(decl.params.map(p => p.name + ": " + type_text(p.shape)), ", ") + ")"
  match decl.result
    TypeExpr t => return start + " -> " + type_text(t)
    NoType => return start

fn diag_text(diag: Diag) -> String
  if diag.line > 0
    return diag.file + ":" + to_string(diag.line) + ": " + diag.message
  return diag.file + ": " + diag.message

fn quote(text: String) -> String
  var out = ["\""]
  for c in chars(text)
    match c
      "\"" => out = out + ["\\\""]
      "\\" => out = out + ["\\\\"]
      "\n" => out = out + ["\\n"]
      _ => out = out + [c]
  return join(out + ["\""], "")

fn named(name: String) -> TypeExpr
  return NamedType(name: name, args: [], cond: NoCond, fields: NoFields, line: 0)

fn alts(shape: TypeExpr) -> List<TypeExpr>
  match shape
    UnionType u => return u.alts
    NamedType => return [shape]

fn op_strength(op: String) -> Int
  match op
    "||" => return 1
    "&&" => return 2
    "+" => return 6
    "-" => return 6
    "*" => return 7
    "/" => return 7
    "%" => return 7
    _ => return 4

// Jak mocno wiąże zapis wyrażenia. 0: jego koniec wziąłby do środka to, co stoi dalej (`x as T or y`,
// `r with a: 1`, `x => y`), więc jako część innego wyrażenia ma nawias.
fn strength(expr: Expr) -> Int
  match expr.kind
    Binary b => return op_strength(b.op)
    NotOp => return 3
    IsType => return 4
    AsType => return 0
    WithFields => return 0
    Lambda => return 0
    Negate => return 8
    TryOp => return 8
    _ => return 10

// Wyrażenie w miejscu, gdzie bez nawiasu stoi tylko to, co wiąże co najmniej tak mocno jak `least`.
fn part(expr: Expr, least: Int) -> String
  if strength(expr) < least
    return "(" + expr_text(expr) + ")"
  return expr_text(expr)

fn parens_if(expr: Expr, needed: Bool) -> String
  if needed
    return "(" + expr_text(expr) + ")"
  return expr_text(expr)

// Czy wyrażenie może stać po `or` bez nawiasu, tak jak wymaga parser.
fn is_single(expr: Expr) -> Bool
  match expr.kind
    Binary => return false
    IsType => return false
    WithFields => return false
    NotOp n => return strength(n.value) < 3 || is_single(n.value)
    _ => return true

fn or_text(expr: Expr) -> String
  return parens_if(expr, not is_single(expr))

// Czy koniec zapisu to `with`, które wzięłoby następną nazwę za swoje pole.
fn is_open(expr: Expr) -> Bool
  match expr.kind
    WithFields => return true
    Lambda l =>
      match l.body
        ExprBody b => return is_open(b.value)
        BlockBody => return false
    AsType a =>
      match a.alt
        ReturnAlt r =>
          match r.value
            Expr x => return is_open(x)
            NoExpr => return false
        // Samo `with` ma już nawias.
        ValueAlt v => return v.value.kind is not WithFields && is_open(v.value)
        _ => return false
    _ => return false

// Argumenty albo pola po przecinku.
fn args_text(args: List<Arg>) -> String
  var out = []
  for i in positions(args)
    arg = at(args, i)
    next_named = i + 1 < len(args) && at(args, i + 1).name is not NoName
    text = parens_if(arg.value, next_named && is_open(arg.value))
    match arg.name
      Named n => out = out + [n.name + ": " + text]
      NoName => out = out + [text]
  return join(out, ", ")

fn positions(args: List<Arg>) -> List<Int>
  var out = []
  for _ in args
    out = out + [len(out)]
  return out

fn expr_text(expr: Expr) -> String
  match expr.kind
    IntLit n => return to_string(n.value)
    DecLit d => return d.text
    FloatLit f => return f.text
    StrLit s => return quote(s.text)
    BoolLit b => return to_string(b.value)
    HtmlLit h => return "html\"" + join(h.parts.map(p => html_text(p)), "") + "\""
    Ident i => return i.name
    ListLit l => return "[" + join(l.items.map(x => expr_text(x)), ", ") + "]"
    Call c => return c.name + "(" + args_text(c.args) + ")"
    MethodCall m =>
      start = part(m.object, 10) + "." + m.name
      if len(m.types) == 0
        return start + "(" + args_text(m.args) + ")"
      return start + "<" + join(m.types.map(t => type_text(t)), ", ") + ">(" + args_text(m.args) + ")"
    FieldOf f => return part(f.object, 10) + "." + f.name
    Binary b => return binary_text(b.op, b.left, b.right)
    NotOp n => return "not " + part(n.value, 3)
    Negate n => return "-" + part(n.value, 8)
    IsType i =>
      if i.negated
        return part(i.value, 5) + " is not " + type_text(i.shape)
      return part(i.value, 5) + " is " + type_text(i.shape)
    AsType a => return part(a.value, 8) + " as " + type_text(a.shape) + alt_text(a.alt)
    WithFields w =>
      return part(w.value, 8) + " with " + args_text(w.fields.map(f => Arg(name: Named(name: f.name), value: f.value)))
    Lambda l =>
      match l.body
        ExprBody b => return l.param + " => " + expr_text(b.value)
        BlockBody => return l.param + " => ..."
    TryOp t => return "try " + part(t.value, 8)

fn html_text(piece: HtmlPart) -> String
  match piece
    HtmlText t => return t.text
    HtmlValue v => return "{" + expr_text(v.value) + "}"

fn binary_text(op: String, left: Expr, right: Expr) -> String
  p = op_strength(op)
  // Porównania się nie łączą, więc nawias ma także lewe.
  if p == 4
    return part(left, 5) + " " + op + " " + part(right, 5)
  return part(left, p) + " " + op + " " + part(right, p + 1)

fn alt_text(alt: MaybeAlt) -> String
  match alt
    NoAlt => return ""
    ReturnAlt r =>
      match r.value
        Expr x => return " or return " + expr_text(x)
        NoExpr => return " or return"
    ValueAlt v => return " or " + or_text(v.value)
    BlockAlt => return " or ..."

fn to_alpha(test: Expr, param: String) -> Expr
  if param == "α"
    return test
  return alpha(test, param)

// Lambda zasłania swój parametr, a lambdy z blokiem, `as` i html zostają bez zmian.
fn alpha(expr: Expr, param: String) -> Expr
  match expr.kind
    Ident i =>
      if i.name == param
        return expr with kind: Ident(name: "α")
      return expr
    FieldOf f => return expr with kind: FieldOf(object: alpha(f.object, param), name: f.name)
    Call c => return expr with kind: Call(name: c.name, args: alpha_args(c.args, param))
    MethodCall m =>
      return expr with kind: MethodCall(object: alpha(m.object, param), name: m.name, types: m.types, args: alpha_args(m.args, param))
    Binary b => return expr with kind: Binary(op: b.op, left: alpha(b.left, param), right: alpha(b.right, param))
    NotOp n => return expr with kind: NotOp(value: alpha(n.value, param))
    Negate n => return expr with kind: Negate(value: alpha(n.value, param))
    TryOp t => return expr with kind: TryOp(value: alpha(t.value, param))
    ListLit l => return expr with kind: ListLit(items: l.items.map(x => alpha(x, param)))
    IsType i => return expr with kind: IsType(value: alpha(i.value, param), shape: i.shape, negated: i.negated)
    WithFields w =>
      fields = w.fields.map(f => WithField(name: f.name, value: alpha(f.value, param)))
      return expr with kind: WithFields(value: alpha(w.value, param), fields: fields)
    Lambda l =>
      match l.body
        ExprBody b =>
          if l.param == param
            return expr
          return expr with kind: Lambda(param: l.param, body: ExprBody(value: alpha(b.value, param)))
        BlockBody => return expr
    _ => return expr

fn alpha_args(args: List<Arg>, param: String) -> List<Arg>
  return args.map(a => Arg(name: a.name, value: alpha(a.value, param)))
