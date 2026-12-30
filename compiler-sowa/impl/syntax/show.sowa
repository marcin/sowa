desc Zapis tokenów i drzewa jak `{:?}` w Ruście. Nazwy pól i wariantów są z lexer.rs i ast.rs.

fn show_tokens(source: String, path: String, tests: Bool) -> String | Diag
  s = try lex(source, path, 1, 0, tests)
  return join(s.tokens.map(t => show_token(t) + "\n"), "")

fn show_token(t: Token) -> String
  return "Token { tok: " + show_kind(t) + ", line: " + to_string(t.line) + ", end: " + to_string(t.end) + " }"

fn show_kind(t: Token) -> String
  match t.kind
    Word => return "Ident(" + debug(t.text) + ")"
    Whole n => return "Int(" + to_string(n.value) + ")"
    Decimal => return "Dec(" + debug(t.text) + ")"
    Quoted => return "Str(" + debug(t.text) + ")"
    Markup m => return "Html([" + join(m.pieces.map(p => show_piece(p)), ", ") + "])"
    Mark => return "Sym(" + debug(t.text) + ")"
    Note n => return "Directive(" + debug(n.word) + ", " + debug(t.text) + ", " + to_string(n.lines) + ")"
    Newline => return "Newline"
    Indent => return "Indent"
    Dedent => return "Dedent"
    End => return "Eof"

fn show_piece(piece: Piece) -> String
  match piece
    Plain p => return "Lit(" + debug(p.text) + ")"
    Code c => return "Expr(" + debug(c.text) + ", " + to_string(c.line) + ")"

fn show_tree(file: SourceFile) -> String
  head = "plik " + file.path + " " + file.module + " impl " + to_string(file.is_impl) + " lib " + to_string(file.is_lib) + "\n"
  header = file.header.map(d => "nagłówek " + show_note(d) + "\n")
  stray = file.stray.map(d => "luzem " + show_note(d) + "\n")
  items = file.items.map(i => show_item(i) + "\n")
  tests = file.tests.map(t => show_test(t) + "\n")
  return join([head] + header + stray + items + tests, "")

fn show_item(item: Item) -> String
  match item
    TypeDecl t => return "Type(" + show_type_decl(t) + ")"
    FnDecl f => return "Fn(" + show_fn(f) + ")"

fn show_type_decl(t: TypeDecl) -> String
  return record("TypeDecl", ["name: " + debug(t.name), line_field(t.line), "body: " + show_type_body(t.body), notes_field(t.directives)])

fn show_type_body(body: TypeBody) -> String
  match body
    Rhs r => return "Rhs(" + show_types(r.alts) + ")"
    RecordBody r => return "Record(" + show_fields(r.fields) + ")"

fn show_fn(f: FnDecl) -> String
  return record("FnDecl", [
    "name: " + debug(f.name),
    line_field(f.line),
    "params: " + list(f.params.map(p => named_type("Param", p.name, p.shape, p.line))),
    "ret: " + show_result(f.result),
    notes_field(f.directives),
    "examples: " + list(f.examples.map(e => show_example(e))),
    "properties: " + list(f.properties.map(p => show_property(p))),
    "body: " + show_maybe_body(f.body),
    "order: " + list(f.order.map(o => "(" + debug(o.kind) + ", " + to_string(o.line) + ")")),
  ])

fn show_result(result: MaybeType) -> String
  match result
    NoType => return "None"
    TypeExpr t => return some(show_type(t))

fn show_maybe_body(body: MaybeBody) -> String
  match body
    NoBody => return "None"
    Body b => return some(show_steps(b.steps))

fn show_note(d: Directive) -> String
  return record("Directive", ["kind: " + debug(d.kind), "text: " + debug(d.text), line_field(d.line), "lines: " + to_string(d.lines)])

fn show_example(e: Example) -> String
  return record("Example", [line_field(e.line), "stmts: " + show_steps(e.steps), "multiline: " + to_string(e.multiline), lines_field(e.lines)])

fn show_property(p: Property) -> String
  return record("Property", [line_field(p.line), "expr: " + show_expr(p.test), "proof: " + to_string(p.proof)])

fn show_test(t: TestDecl) -> String
  return record("TestDecl", ["name: " + debug(t.name), line_field(t.line), "stmts: " + show_steps(t.steps), lines_field(t.lines)])

fn show_type(shape: TypeExpr) -> String
  match shape
    UnionType u => return "Union(" + show_types(u.alts) + ")"
    NamedType n =>
      return record("Name", ["name: " + debug(n.name), "args: " + show_types(n.args), "cond: " + show_cond(n.cond), "fields: " + show_maybe_fields(n.fields), line_field(n.line)])

fn show_types(shapes: List<TypeExpr>) -> String
  return list(shapes.map(t => show_type(t)))

fn show_cond(cond: MaybeCond) -> String
  match cond
    NoCond => return "None"
    Cond c => return some(record("Cond", ["param: " + debug(c.param), "named: " + to_string(c.named), "expr: " + show_expr(c.test)]))

fn show_maybe_fields(fields: MaybeFields) -> String
  match fields
    NoFields => return "None"
    Fields f => return some(show_fields(f.list))

fn show_fields(fields: List<Field>) -> String
  return list(fields.map(f => named_type("Field", f.name, f.shape, f.line)))

fn named_type(kind: String, name: String, shape: TypeExpr, line: Int) -> String
  return record(kind, ["name: " + debug(name), "ty: " + show_type(shape), line_field(line)])

fn show_steps(steps: List<Stmt>) -> String
  return list(steps.map(s => show_step(s)))

fn show_step(step: Stmt) -> String
  match step
    SetStmt s => return record("Set", ["name: " + debug(s.name), "is_var: " + to_string(s.is_var), "expr: " + show_expr(s.value), line_field(s.line)])
    ReturnStmt s => return record("Return", ["expr: " + show_maybe(s.value), line_field(s.line)])
    ExprStmt s => return record("Expr", ["expr: " + show_expr(s.value), line_field(s.line)])
    IfStmt s =>
      return record("If", ["cond: " + show_expr(s.cond), "then: " + show_steps(s.then), "els: " + show_maybe_body(s.otherwise), line_field(s.line)])
    ForStmt s =>
      return record("For", ["var: " + debug(s.name), "iter: " + show_expr(s.list), "body: " + show_steps(s.body), line_field(s.line)])
    WhileStmt s => return record("While", ["cond: " + show_expr(s.cond), "body: " + show_steps(s.body), line_field(s.line)])
    MatchStmt s => return record("Match", ["subjects: " + show_exprs(s.subjects), "arms: " + list(s.arms.map(a => show_arm(a))), line_field(s.line)])

fn show_arm(arm: Arm) -> String
  return record("Arm", ["pats: " + list(arm.patterns.map(p => show_pattern(p))), "body: " + show_steps(arm.body), line_field(arm.line)])

fn show_pattern(pattern: Pattern) -> String
  match pattern
    AnyPattern => return "Wild"
    TextPattern p => return "Str(" + debug(p.text) + ")"
    ListPattern p => return "List(" + list(p.items.map(i => show_pattern(i))) + ")"
    BindPattern p => return "Bind(" + debug(p.name) + ")"
    NamePattern p => return record("Name", ["name: " + debug(p.name), "bind: " + show_name(p.bind)])

fn show_name(name: MaybeName) -> String
  match name
    NoName => return "None"
    Named n => return some(debug(n.name))

fn show_expr(expr: Expr) -> String
  return record("Expr", ["kind: " + show_expr_kind(expr.kind), line_field(expr.line)])

fn show_exprs(exprs: List<Expr>) -> String
  return list(exprs.map(e => show_expr(e)))

fn show_maybe(expr: MaybeExpr) -> String
  match expr
    NoExpr => return "None"
    Expr e => return some(show_expr(e))

fn show_expr_kind(kind: ExprKind) -> String
  match kind
    IntLit e => return "Int(" + to_string(e.value) + ")"
    DecLit e => return "Dec(" + debug(e.text) + ")"
    FloatLit e => return "Float(" + debug(e.text) + ")"
    StrLit e => return "Str(" + debug(e.text) + ")"
    BoolLit e => return "Bool(" + to_string(e.value) + ")"
    HtmlLit e => return "Html(" + list(e.parts.map(p => show_part(p))) + ")"
    Ident e => return "Ident(" + debug(e.name) + ")"
    ListLit e => return "List(" + show_exprs(e.items) + ")"
    Call e => return record("Call", ["name: " + debug(e.name), "args: " + show_args(e.args)])
    MethodCall e =>
      return record("Method", ["obj: " + show_expr(e.object), "name: " + debug(e.name), "targs: " + show_types(e.types), "args: " + show_args(e.args)])
    FieldOf e => return record("Field", ["obj: " + show_expr(e.object), "name: " + debug(e.name)])
    Binary e => return record("Bin", ["op: " + debug(e.op), "l: " + show_expr(e.left), "r: " + show_expr(e.right)])
    NotOp e => return "Not(" + show_expr(e.value) + ")"
    Negate e => return "Neg(" + show_expr(e.value) + ")"
    IsType e => return record("Is", ["e: " + show_expr(e.value), "ty: " + show_type(e.shape), "neg: " + to_string(e.negated)])
    AsType e => return record("As", ["e: " + show_expr(e.value), "ty: " + show_type(e.shape), "alt: " + show_alt(e.alt)])
    WithFields e =>
      fields = e.fields.map(f => "(" + debug(f.name) + ", " + show_expr(f.value) + ")")
      return record("With", ["e: " + show_expr(e.value), "fields: " + list(fields)])
    Lambda e => return record("Lambda", ["param: " + debug(e.param), "body: " + show_lambda_body(e.body)])
    TryOp e => return "Try(" + show_expr(e.value) + ")"

fn show_part(part: HtmlPart) -> String
  match part
    HtmlText p => return "Lit(" + debug(p.text) + ")"
    HtmlValue p => return "Expr(" + show_expr(p.value) + ")"

fn show_args(args: List<Arg>) -> String
  return list(args.map(a => record("Arg", ["name: " + show_name(a.name), "value: " + show_expr(a.value)])))

fn show_alt(alt: MaybeAlt) -> String
  match alt
    NoAlt => return "None"
    ReturnAlt a => return "Some(Return(" + show_maybe(a.value) + "))"
    ValueAlt a => return "Some(Value(" + show_expr(a.value) + "))"
    BlockAlt a => return "Some(Block(" + show_steps(a.steps) + "))"

fn show_lambda_body(body: LambdaBody) -> String
  match body
    ExprBody b => return "Expr(" + show_expr(b.value) + ")"
    BlockBody b => return "Block(" + show_steps(b.steps) + ")"

// ---- Wspólne kawałki zapisu ----

fn record(name: String, fields: List<String>) -> String
  return name + " { " + join(fields, ", ") + " }"

fn list(items: List<String>) -> String
  return "[" + join(items, ", ") + "]"

fn some(text: String) -> String
  return "Some(" + text + ")"

fn line_field(line: Int) -> String
  return "line: " + to_string(line)

fn lines_field(lines: Int) -> String
  return "nlines: " + to_string(lines)

fn notes_field(notes: List<Directive>) -> String
  return "directives: " + list(notes.map(d => show_note(d)))

fn debug(text: String) -> String
  return "\"" + join(chars(text).map(c => debug_char(c)), "") + "\""

fn debug_char(c: String) -> String
  match c
    "\"" => return "\\\""
    "\\" => return "\\\\"
    "\n" => return "\\n"
    "\r" => return "\\r"
    "\t" => return "\\t"
    _ =>
      if (c >= " " && c <= "~") || (c > "~" && is_printable(c))
        return c
      if c == char(0)
        return "\\0"
      return "\\u{" + hex(code_of(c)) + "}"

// Numer znaku z jego zapisu w UTF-8.
fn code_of(c: String) -> Int
  code = to_bytes(c)
  first = at(code, 0)
  if len(code) == 1
    return first
  var value = first % 32
  if len(code) == 3
    value = first % 16
  if len(code) == 4
    value = first % 8
  var i = 1
  while i < len(code)
    value = value * 64 + at(code, i) % 64
    i = i + 1
  return value

fn hex(value: Int) -> String
  digit = at(chars("0123456789abcdef"), value % 16)
  if value < 16
    return digit
  return hex(value / 16) + digit
