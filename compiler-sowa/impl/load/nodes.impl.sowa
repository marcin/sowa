fn file_nodes(file: SourceFile) -> List<Node>
  var out = []
  for item in file.items
    match item
      TypeDecl t =>
        match t.body
          Rhs r => out = add_types(out, r.alts)
          RecordBody r => out = add_fields(out, r.fields)
      FnDecl d =>
        for p in d.params
          out = add_type(out, p.shape)
        match d.result
          TypeExpr t => out = add_type(out, t)
          NoType => out = out
        for x in d.examples
          out = add_steps(out, x.steps)
        for p in d.properties
          out = add_expr(out, p.test)
        out = add_body(out, d.body)
  for t in file.tests
    out = add_steps(out, t.steps)
  return out

fn steps_nodes(steps: List<Stmt>) -> List<Node>
  return add_steps([], steps)

fn add_types(found: List<Node>, shapes: List<TypeExpr>) -> List<Node>
  var out = found
  for s in shapes
    out = add_type(out, s)
  return out

fn add_fields(found: List<Node>, fields: List<Field>) -> List<Node>
  var out = found
  for f in fields
    out = add_type(out, f.shape)
  return out

fn add_type(found: List<Node>, shape: TypeExpr) -> List<Node>
  match shape
    UnionType u => return add_types(found, u.alts)
    NamedType t =>
      var out = add_types(found, t.args)
      match t.cond
        Cond c => out = add_expr(out, c.test)
        NoCond => out = out
      match t.fields
        Fields f => out = add_fields(out, f.list)
        NoFields => out = out
      return out + [TypeNode(name: t.name, line: t.line)]

fn add_pattern(found: List<Node>, pattern: Pattern, line: Int) -> List<Node>
  match pattern
    ListPattern l =>
      var out = found
      for p in l.items
        out = add_pattern(out, p, line)
      return out
    NamePattern n => return found + [PatternNode(name: n.name, line: line)]
    _ => return found

fn add_body(found: List<Node>, body: MaybeBody) -> List<Node>
  match body
    Body b => return add_steps(found, b.steps)
    NoBody => return found

fn add_steps(found: List<Node>, steps: List<Stmt>) -> List<Node>
  var out = found
  for s in steps
    match s
      SetStmt x => out = add_expr(out, x.value)
      ExprStmt x => out = add_expr(out, x.value)
      ReturnStmt x => out = add_maybe(out, x.value)
      IfStmt x => out = add_body(add_steps(add_expr(out, x.cond), x.then), x.otherwise)
      ForStmt x => out = add_steps(add_expr(out, x.list), x.body)
      WhileStmt x => out = add_steps(add_expr(out, x.cond), x.body)
      MatchStmt x =>
        out = add_exprs(out, x.subjects)
        for a in x.arms
          for p in a.patterns
            out = add_pattern(out, p, a.line)
          out = add_steps(out, a.body)
  return out

fn add_maybe(found: List<Node>, value: MaybeExpr) -> List<Node>
  match value
    Expr x => return add_expr(found, x)
    NoExpr => return found

fn add_exprs(found: List<Node>, exprs: List<Expr>) -> List<Node>
  var out = found
  for x in exprs
    out = add_expr(out, x)
  return out

fn add_args(found: List<Node>, args: List<Arg>) -> List<Node>
  var out = found
  for a in args
    out = add_expr(out, a.value)
  return out

fn add_expr(found: List<Node>, expr: Expr) -> List<Node>
  return add_inner(found, expr) + [ExprNode(expr: expr)]

fn add_inner(found: List<Node>, expr: Expr) -> List<Node>
  match expr.kind
    HtmlLit h =>
      var out = found
      for p in h.parts
        match p
          HtmlValue v => out = add_expr(out, v.value)
          HtmlText => out = out
      return out
    ListLit l => return add_exprs(found, l.items)
    Call c => return add_args(found, c.args)
    MethodCall m => return add_args(add_types(add_expr(found, m.object), m.types), m.args)
    FieldOf f => return add_expr(found, f.object)
    NotOp n => return add_expr(found, n.value)
    Negate n => return add_expr(found, n.value)
    TryOp t => return add_expr(found, t.value)
    Binary b => return add_expr(add_expr(found, b.left), b.right)
    IsType i => return add_type(add_expr(found, i.value), i.shape)
    AsType a =>
      out = add_type(add_expr(found, a.value), a.shape)
      match a.alt
        ValueAlt v => return add_expr(out, v.value)
        ReturnAlt r => return add_maybe(out, r.value)
        BlockAlt b => return add_steps(out, b.steps)
        NoAlt => return out
    WithFields w =>
      var out = add_expr(found, w.value)
      for f in w.fields
        out = add_expr(out, f.value)
      return out
    Lambda l =>
      match l.body
        ExprBody b => return add_expr(found, b.value)
        BlockBody b => return add_steps(found, b.steps)
    _ => return found

// Zmiana drzewa.

fn change_file(pass: Pass, file: SourceFile) -> SourceFile
  tests = file.tests.map(t => t with steps: change_steps(pass, t.steps))
  return file with items: file.items.map(i => change_item(pass, i)), tests: tests

fn change_item(pass: Pass, item: Item) -> Item
  match item
    TypeDecl t => return t with name: own_name(pass, t.name), body: change_type_body(pass, t.body)
    FnDecl d =>
      params = d.params.map(p => p with shape: change_type(pass, p.shape))
      examples = d.examples.map(x => x with steps: change_steps(pass, x.steps))
      properties = d.properties.map(p => p with test: change(pass, p.test))
      result = change_result(pass, d.result)
      body = change_body(pass, d.body)
      return d with name: own_name(pass, d.name), params: params, result: result, examples: examples, properties: properties, body: body

fn own_name(pass: Pass, name: String) -> String
  match pass
    Rename r => return r.place + "." + name
    _ => return name

fn change_type_body(pass: Pass, body: TypeBody) -> TypeBody
  match body
    Rhs r => return Rhs(alts: r.alts.map(t => change_type(pass, t)))
    RecordBody r => return RecordBody(fields: change_fields(pass, r.fields))

fn change_fields(pass: Pass, fields: List<Field>) -> List<Field>
  return fields.map(f => f with shape: change_type(pass, f.shape))

fn change_result(pass: Pass, result: MaybeType) -> MaybeType
  match result
    TypeExpr t => return change_type(pass, t)
    NoType => return NoType

fn change_type(pass: Pass, shape: TypeExpr) -> TypeExpr
  match shape
    UnionType u => return UnionType(alts: u.alts.map(t => change_type(pass, t)))
    NamedType t =>
      args = t.args.map(a => change_type(pass, a))
      return NamedType(name: type_name(pass, t.name), args: args, cond: change_cond(pass, t.cond), fields: change_variant(pass, t.fields), line: t.line)

fn change_cond(pass: Pass, cond: MaybeCond) -> MaybeCond
  match cond
    Cond c => return c with test: change(pass, c.test)
    NoCond => return NoCond

fn change_variant(pass: Pass, fields: MaybeFields) -> MaybeFields
  match fields
    Fields f => return Fields(list: change_fields(pass, f.list))
    NoFields => return NoFields

fn type_name(pass: Pass, name: String) -> String
  match pass
    Rename r =>
      if type_public(r.own, name) is Bool
        return r.place + "." + name
      return name
    _ => return name

fn type_public(own: Names, name: String) -> Bool | NoKey
  match get(own.types, name)
    Bool public => return public
    NoKey =>
      variant = try get(own.variants, name)
      return variant.public

fn change_pattern(pass: Pass, pattern: Pattern) -> Pattern
  match pattern
    ListPattern l => return ListPattern(items: l.items.map(p => change_pattern(pass, p)))
    NamePattern n => return NamePattern(name: type_name(pass, n.name), bind: n.bind)
    _ => return pattern

fn change_body(pass: Pass, body: MaybeBody) -> MaybeBody
  match body
    Body b => return Body(steps: change_steps(pass, b.steps))
    NoBody => return NoBody

fn change_steps(pass: Pass, steps: List<Stmt>) -> List<Stmt>
  return steps.map(s => change_step(pass, s))

fn change_step(pass: Pass, step: Stmt) -> Stmt
  match step
    SetStmt x => return x with value: change(pass, x.value)
    ExprStmt x => return x with value: change(pass, x.value)
    ReturnStmt x => return x with value: change_maybe(pass, x.value)
    IfStmt x => return x with cond: change(pass, x.cond), then: change_steps(pass, x.then), otherwise: change_body(pass, x.otherwise)
    ForStmt x => return x with list: change(pass, x.list), body: change_steps(pass, x.body)
    WhileStmt x => return x with cond: change(pass, x.cond), body: change_steps(pass, x.body)
    MatchStmt x => return x with subjects: change_all(pass, x.subjects), arms: x.arms.map(a => change_arm(pass, a))

fn change_arm(pass: Pass, arm: Arm) -> Arm
  return arm with patterns: arm.patterns.map(p => change_pattern(pass, p)), body: change_steps(pass, arm.body)

fn change_maybe(pass: Pass, value: MaybeExpr) -> MaybeExpr
  match value
    Expr x => return change(pass, x)
    NoExpr => return NoExpr

fn change_all(pass: Pass, exprs: List<Expr>) -> List<Expr>
  return exprs.map(x => change(pass, x))

fn change_args(pass: Pass, args: List<Arg>) -> List<Arg>
  return args.map(a => a with value: change(pass, a.value))

// Najpierw to, co w środku, potem samo wyrażenie.
fn change(pass: Pass, expr: Expr) -> Expr
  inner = change_inner(pass, expr.kind)
  match pass
    Qualify q => return expr with kind: qualified(q.known, inner)
    Rename r => return expr with kind: renamed(r.place, r.own, inner)
    Literals l => return expr with kind: number(l, expr.id, inner)

fn change_inner(pass: Pass, kind: ExprKind) -> ExprKind
  match kind
    HtmlLit h => return HtmlLit(parts: h.parts.map(p => change_part(pass, p)))
    ListLit l => return ListLit(items: change_all(pass, l.items))
    Call c => return Call(name: c.name, args: change_args(pass, c.args))
    MethodCall m =>
      types = m.types.map(t => change_type(pass, t))
      return MethodCall(object: change(pass, m.object), name: m.name, types: types, args: change_args(pass, m.args))
    FieldOf f => return FieldOf(object: change(pass, f.object), name: f.name)
    Binary b => return Binary(op: b.op, left: change(pass, b.left), right: change(pass, b.right))
    NotOp n => return NotOp(value: change(pass, n.value))
    Negate n => return Negate(value: change(pass, n.value))
    TryOp t => return TryOp(value: change(pass, t.value))
    IsType i => return IsType(value: change(pass, i.value), shape: change_type(pass, i.shape), negated: i.negated)
    AsType a => return AsType(value: change(pass, a.value), shape: change_type(pass, a.shape), alt: change_alt(pass, a.alt))
    WithFields w => return WithFields(value: change(pass, w.value), fields: w.fields.map(f => f with value: change(pass, f.value)))
    Lambda l =>
      match l.body
        ExprBody b => return Lambda(param: l.param, body: ExprBody(value: change(pass, b.value)))
        BlockBody b => return Lambda(param: l.param, body: BlockBody(steps: change_steps(pass, b.steps)))
    _ => return kind

fn change_part(pass: Pass, part: HtmlPart) -> HtmlPart
  match part
    HtmlValue v => return HtmlValue(value: change(pass, v.value))
    HtmlText => return part

fn change_alt(pass: Pass, alt: MaybeAlt) -> MaybeAlt
  match alt
    ValueAlt v => return ValueAlt(value: change(pass, v.value))
    ReturnAlt r => return ReturnAlt(value: change_maybe(pass, r.value))
    BlockAlt b => return BlockAlt(steps: change_steps(pass, b.steps))
    NoAlt => return NoAlt

fn qualified(known: Known, kind: ExprKind) -> ExprKind
  match kind
    MethodCall m =>
      place = place_name(known, m.object)
      if place != ""
        return Call(name: place + "." + m.name, args: m.args)
      return kind
    FieldOf f =>
      place = place_name(known, f.object)
      if place != ""
        return Ident(name: place + "." + f.name)
      return kind
    _ => return kind

fn place_name(known: Known, object: Expr) -> String
  match object.kind
    Ident i =>
      if has_key(known.places, i.name)
        return i.name
      return ""
    _ => return ""

fn renamed(place: String, own: Names, kind: ExprKind) -> ExprKind
  match kind
    Ident i =>
      if has_key(own.variants, i.name)
        return Ident(name: place + "." + i.name)
      return kind
    Call c =>
      if has_key(own.fns, c.name) || type_public(own, c.name) is Bool
        return Call(name: place + "." + c.name, args: c.args)
      if starts_with(c.name, rust_call())
        return Call(name: rust_call() + place + "." + drop_prefix(c.name, rust_call()), args: c.args)
      return kind
    _ => return kind

fn number(found: Literals, id: Int, kind: ExprKind) -> ExprKind
  match kind
    DecLit d =>
      if has_key(found.money, id)
        return kind
      return FloatLit(text: d.text)
    IntLit n =>
      if has_key(found.int_float, id)
        return FloatLit(text: to_string(n.value))
      if has_key(found.int_money, id)
        return DecLit(text: to_string(n.value))
      return kind
    ListLit l =>
      if len(l.items.filter(x => is_float(x))) > 0
        return ListLit(items: l.items.map(x => as_float(x)))
      return kind
    _ => return kind

// `[3, 0.5]` to lista Float: bez tego `at(xs, 0) / n` dzieliłoby całkowicie.
fn is_float(expr: Expr) -> Bool
  match expr.kind
    FloatLit => return true
    Negate n => return is_float(n.value)
    _ => return false

fn as_float(expr: Expr) -> Expr
  match expr.kind
    IntLit n => return expr with kind: FloatLit(text: to_string(n.value))
    Negate n => return expr with kind: Negate(value: as_float(n.value))
    _ => return expr
