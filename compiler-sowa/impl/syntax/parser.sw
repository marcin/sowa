desc
  Parser plików, definicji i instrukcji. Funkcje czytają od tokenu `pos` i zwracają to, co przeczytały,
  razem z miejscem następnego tokenu.

type NameAt
  name: String
  pos: Int

type FieldAt
  field: Field
  pos: Int

type FieldsAt
  fields: List<Field>
  pos: Int

type TypeAt
  shape: TypeExpr
  pos: Int

type NotesAt
  notes: List<Directive>
  pos: Int

type ItemAt
  item: Item
  pos: Int

type FnAt
  decl: FnDecl
  pos: Int

type StmtAt
  step: Stmt
  pos: Int

type StepsAt
  steps: List<Stmt>
  pos: Int

type ArmAt
  arm: Arm
  pos: Int

type PatternAt
  pattern: Pattern
  pos: Int

type ExprAt
  expr: Expr
  pos: Int

type ArgsAt
  args: List<Arg>
  pos: Int

type AltAt
  alt: Alt
  pos: Int

type TypesAt
  types: List<TypeExpr>
  pos: Int

fn parse_file(source: String, path: String, module: String, is_impl: Bool, first_id: Int) -> ParsedFile | Diag
  s = try lex(source, path, 1, first_id, false)
  var file = empty_file(path, module, is_impl)
  var pos = skip_lines(s, 0)
  while kind(s, pos) is not End
    if kind(s, pos) is Note
      note = note_at(s, pos)
      if len(file.items) == 0
        file = file with header: file.header + [note]
      else
        file = file with stray: file.stray + [note]
      pos = try line_end_at(s, pos + 1)
    else
      item = try item(s, pos)
      file = file with items: file.items + [item.item]
      pos = item.pos
    pos = skip_lines(s, pos)
  return ParsedFile(file: file, next_id: first_id + len(source) + 1)

fn item(s: Source, pos: Int) -> ItemAt | Diag
  if is_word(s, pos, "type")
    return type_decl(s, pos)
  if is_word(s, pos, "fn")
    decl = try fn_decl(s, pos)
    return ItemAt(item: decl.decl, pos: decl.pos)
  if is_word(s, pos, "test")
    return fail(s, pos, "blok `test` stoi w plikach w tests/")
  return fail(s, pos, "oczekiwano `fn` albo `type`, jest " + show(s, pos))

fn parse_tests(source: String, path: String, module: String, first_id: Int) -> ParsedFile | Diag
  s = try lex(source, path, 1, first_id, true)
  var file = empty_file(path, module, false)
  var pos = skip_lines(s, 0)
  while kind(s, pos) is not End
    if is_word(s, pos, "fn")
      decl = try fn_decl(s, pos)
      file = file with items: file.items + [decl.decl]
      pos = decl.pos
    else
      steps = try test_steps(s, pos)
      line = line_at(s, pos)
      test = TestDecl(name: peek(s, pos).text, line: line, steps: steps.steps, lines: last_line(s, steps.pos) - line + 1)
      file = file with tests: file.tests + [test]
      pos = steps.pos
    pos = skip_lines(s, pos)
  return ParsedFile(file: file, next_id: first_id + len(source) + 1)

fn test_steps(s: Source, pos: Int) -> StepsAt | Diag
  match kind(s, pos)
    Note n =>
      if n.word != "test"
        return fail(s, pos, "`" + n.word + "` stoi w specyfikacji, a tu są same testy")
      if peek(s, pos).text == ""
        return fail(s, pos, "po `test` stoi krótki opis tego, co się sprawdza, np. test Program wita po imieniu")
      if not opens_block(s, pos + 1)
        return fail(s, pos + 1, "pod `test` brakuje wciętych kroków")
      return block(s, pos + 1)
    _ =>
      if is_word(s, pos, "type")
        return fail(s, pos, "typy stoją w specyfikacji, a tu są same testy")
      return fail(s, pos, "oczekiwano `fn` albo `test`, jest " + show(s, pos))

fn parse_block(code: String, path: String, line: Int, first_id: Int) -> ParsedBlock | Diag
  s = try lex(code, path, line, first_id, false)
  var steps = []
  var pos = skip_lines(s, 0)
  while kind(s, pos) is not End
    step = try stmt(s, pos)
    steps = steps + [step.step]
    pos = skip_lines(s, step.pos)
  return ParsedBlock(steps: steps, next_id: first_id + len(code) + 1)

fn empty_file(path: String, module: String, is_impl: Bool) -> SourceFile
  return SourceFile(path: path, module: module, is_impl: is_impl, is_lib: false, header: [], items: [], tests: [], stray: [])

fn note_at(s: Source, pos: Int) -> Directive
  token = peek(s, pos)
  match token.kind
    Note n => return Directive(kind: n.word, text: token.text, line: token.line, lines: n.lines)
    _ => return Directive(kind: "", text: "", line: token.line, lines: 0)

fn notes(s: Source, start: Int) -> NotesAt | Diag
  var found = []
  var pos = start
  while kind(s, pos) is Note
    found = found + [note_at(s, pos)]
    pos = skip_lines(s, try line_end_at(s, pos + 1))
  return NotesAt(notes: found, pos: pos)

fn type_decl(s: Source, start: Int) -> ItemAt | Diag
  line = line_at(s, start)
  name = try name_at(s, start + 1)
  if is_mark(s, name.pos, "=")
    return type_rhs(s, name, line)
  var pos = try line_end_at(s, name.pos)
  if kind(s, pos) is not Indent
    return ItemAt(item: TypeDecl(name: name.name, line: line, body: RecordBody(fields: []), directives: []), pos: pos)
  notes = try notes(s, skip_lines(s, pos + 1))
  pos = notes.pos
  var fields = []
  while not ends_block(s, pos)
    field = try field(s, pos)
    fields = fields + [field.field]
    pos = skip_lines(s, try line_end_at(s, field.pos))
  return ItemAt(item: TypeDecl(name: name.name, line: line, body: RecordBody(fields: fields), directives: notes.notes), pos: pos + 1)

fn type_rhs(s: Source, name: NameAt, line: Int) -> ItemAt | Diag
  shape = try type_expr(s, name.pos + 1)
  body = Rhs(alts: names.alts(shape.shape))
  pos = try line_end_at(s, shape.pos)
  if kind(s, pos) is not Indent
    return ItemAt(item: TypeDecl(name: name.name, line: line, body: body, directives: []), pos: pos)
  notes = try notes(s, skip_lines(s, pos + 1))
  if kind(s, notes.pos) is not Dedent
    return fail(s, notes.pos, "pod typem mogą stać tylko desc, doc i why")
  return ItemAt(item: TypeDecl(name: name.name, line: line, body: body, directives: notes.notes), pos: notes.pos + 1)

fn field(s: Source, pos: Int) -> FieldAt | Diag
  name = try name_at(s, pos)
  shape = try type_expr(s, try expect(s, name.pos, ":"))
  return FieldAt(field: Field(name: name.name, shape: shape.shape, line: line_at(s, pos)), pos: shape.pos)

// Pola albo parametry do `)`. pos stoi po `(`.
fn fields(s: Source, start: Int) -> FieldsAt | Diag
  var found = []
  var pos = start
  while not is_mark(s, pos, ")")
    field = try field(s, pos)
    found = found + [field.field]
    pos = try comma_or(s, field.pos, ")")
  return FieldsAt(fields: found, pos: pos + 1)

fn type_expr(s: Source, start: Int) -> TypeAt | Diag
  first = try type_term(s, start)
  if not is_mark(s, first.pos, "|")
    return first
  var alts = [first.shape]
  var pos = first.pos
  while is_mark(s, pos, "|")
    alt = try type_term(s, pos + 1)
    alts = alts + [alt.shape]
    pos = alt.pos
  return TypeAt(shape: UnionType(alts: alts), pos: pos)

fn type_term(s: Source, start: Int) -> TypeAt | Diag
  line = line_at(s, start)
  name = try lib_name(s, try name_at(s, start))
  var args = []
  var pos = name.pos
  if is_mark(s, pos, "<")
    while pos == name.pos || is_mark(s, pos, ",")
      arg = try type_expr(s, pos + 1)
      args = args + [arg.shape]
      pos = arg.pos
    pos = try expect(s, pos, ">")
  plain = NamedType(name: name.name, args: args, cond: NoCond, fields: NoFields, line: line)
  if not is_mark(s, pos, "(")
    return TypeAt(shape: plain, pos: pos)
  pos = pos + 1
  if kind(s, pos) is Word && is_mark(s, pos + 1, ":")
    fields = try fields(s, pos)
    return TypeAt(shape: (plain with fields: Fields(list: fields.fields)), pos: fields.pos)
  named = kind(s, pos) is Word && is_mark(s, pos + 1, "=>")
  var param = "α"
  if named
    given = try name_at(s, pos)
    param = given.name
    pos = pos + 2
  test = try expr(s, pos)
  cond = Cond(param: param, named: named, test: test.expr)
  return TypeAt(shape: (plain with cond: cond), pos: try expect(s, test.pos, ")"))

// Typ albo wariant z biblioteki: `slownie.Currency` to jedna nazwa z kropką.
fn lib_name(s: Source, name: NameAt) -> NameAt | Diag
  if starts_upper(name.name) || not is_mark(s, name.pos, ".")
    return name
  inner = try name_at(s, name.pos + 1)
  return inner with name: name.name + "." + inner.name

fn fn_decl(s: Source, start: Int) -> FnAt | Diag
  name = try name_at(s, start + 1)
  params = try fields(s, try expect(s, name.pos, "("))
  var result = NoType
  var pos = params.pos
  if is_mark(s, pos, "->")
    shape = try type_expr(s, pos + 1)
    result = shape.shape
    pos = shape.pos
  pos = try line_end_at(s, pos)
  decl = FnDecl(
    name: name.name, line: line_at(s, start),
    params: params.fields.map(f => Param(name: f.name, shape: f.shape, line: f.line)), result: result,
    directives: [], examples: [], properties: [], body: NoBody, order: [],
  )
  if kind(s, pos) is not Indent
    return FnAt(decl: decl, pos: pos)
  return fn_block(s, decl, pos + 1)

fn fn_block(s: Source, begun: FnDecl, start: Int) -> FnAt | Diag
  var decl = begun
  var steps = []
  var pos = skip_lines(s, start)
  while not ends_block(s, pos)
    if is_fn_note(s, pos)
      if kind(s, pos) is Note && len(steps) > 0
        return fail(s, pos, show(s, pos) + " musi stać przed kodem funkcji")
      noted = try fn_note(s, decl, pos)
      pos = noted.pos
      decl = noted.decl
    else
      step = try stmt(s, pos)
      steps = steps + [step.step]
      pos = step.pos
    pos = skip_lines(s, pos)
  if len(steps) > 0
    decl = decl with body: Body(steps: steps)
  return FnAt(decl: decl, pos: after_block(s, pos))

fn is_fn_note(s: Source, pos: Int) -> Bool
  return kind(s, pos) is Note || is_word(s, pos, "example") || is_word(s, pos, "property") || is_word(s, pos, "proof")

// Linia pod sygnaturą: opis, przykład, własność albo dowód.
fn fn_note(s: Source, decl: FnDecl, pos: Int) -> FnAt | Diag
  line = line_at(s, pos)
  if kind(s, pos) is Note
    note = note_at(s, pos)
    after = try line_end_at(s, pos + 1)
    order = OrderLine(kind: note.kind, line: line)
    return FnAt(decl: (decl with directives: decl.directives + [note], order: decl.order + [order]), pos: after)
  order = OrderLine(kind: peek(s, pos).text, line: line)
  if order.kind != "example"
    test = try expr(s, pos + 1)
    after = try line_end_at(s, test.pos)
    property = Property(line: line, test: test.expr, proof: order.kind == "proof")
    return FnAt(decl: (decl with properties: decl.properties + [property], order: decl.order + [order]), pos: after)
  sample = try example_at(s, pos + 1, line)
  return FnAt(decl: (decl with examples: decl.examples + [sample.sample], order: decl.order + [order]), pos: sample.pos)

type ExampleAt
  sample: Example
  pos: Int

fn example_at(s: Source, pos: Int, line: Int) -> ExampleAt | Diag
  if opens_block(s, pos)
    steps = try block(s, pos)
    long = Example(line: line, steps: steps.steps, multiline: true, lines: last_line(s, steps.pos) - line + 1)
    return ExampleAt(sample: long, pos: steps.pos)
  test = try expr(s, pos)
  step = ExprStmt(value: test.expr, line: line)
  short = Example(line: line, steps: [step], multiline: false, lines: last_line(s, test.pos) - line + 1)
  return ExampleAt(sample: short, pos: try line_end_at(s, test.pos))

fn block(s: Source, start: Int) -> StepsAt | Diag
  var pos = start
  if kind(s, pos) is Newline
    pos = pos + 1
  if kind(s, pos) is not Indent
    return fail(s, pos, "oczekiwano bloku z wcięciem")
  pos = skip_lines(s, pos + 1)
  var steps = []
  while not ends_block(s, pos)
    step = try stmt(s, pos)
    steps = steps + [step.step]
    pos = skip_lines(s, step.pos)
  return StepsAt(steps: steps, pos: after_block(s, pos))

fn stmt(s: Source, pos: Int) -> StmtAt | Diag
  line = line_at(s, pos)
  token = peek(s, pos)
  if token.kind is Word
    match token.text
      "return" => return return_stmt(s, pos + 1, line)
      "if" => return if_stmt(s, pos + 1, line)
      "for" => return for_stmt(s, pos + 1, line)
      "match" => return match_stmt(s, pos + 1, line)
      "while" =>
        cond = try expr(s, pos + 1)
        body = try block(s, cond.pos)
        return StmtAt(step: WhileStmt(cond: cond.expr, body: body.steps, line: line), pos: body.pos)
      "var" =>
        name = try name_at(s, pos + 1)
        return set_stmt(s, name.name, true, try expect(s, name.pos, "="), line)
      _ =>
        if is_mark(s, pos + 1, "=") && not is_keyword(token.text)
          return set_stmt(s, token.text, false, pos + 2, line)
  value = try expr(s, pos)
  return StmtAt(step: ExprStmt(value: value.expr, line: line), pos: try stmt_end(s, value.pos))

fn set_stmt(s: Source, name: String, is_var: Bool, pos: Int, line: Int) -> StmtAt | Diag
  value = try expr(s, pos)
  return StmtAt(step: SetStmt(name: name, is_var: is_var, value: value.expr, line: line), pos: try stmt_end(s, value.pos))

fn return_stmt(s: Source, pos: Int, line: Int) -> StmtAt | Diag
  if ends_line(s, pos)
    return StmtAt(step: ReturnStmt(value: NoExpr, line: line), pos: try line_end_at(s, pos))
  value = try expr(s, pos)
  return StmtAt(step: ReturnStmt(value: value.expr, line: line), pos: try stmt_end(s, value.pos))

fn if_stmt(s: Source, start: Int, line: Int) -> StmtAt | Diag
  cond = try expr(s, start)
  then = try block(s, cond.pos)
  done = IfStmt(cond: cond.expr, then: then.steps, otherwise: NoBody, line: line)
  if not is_word(s, then.pos, "else")
    return StmtAt(step: done, pos: then.pos)
  if is_word(s, then.pos + 1, "if")
    next = try stmt(s, then.pos + 1)
    return StmtAt(step: (done with otherwise: Body(steps: [next.step])), pos: next.pos)
  otherwise = try block(s, then.pos + 1)
  return StmtAt(step: (done with otherwise: Body(steps: otherwise.steps)), pos: otherwise.pos)

fn for_stmt(s: Source, start: Int, line: Int) -> StmtAt | Diag
  one_name = "for ma jedną zmienną i idzie po liście; po słowniku: `for k in keys(m)`, a wartość daje get(m, k)"
  if is_mark(s, start, "(")
    return fail(s, start, one_name)
  name = try name_at(s, start)
  if is_mark(s, name.pos, ",")
    return fail(s, name.pos, one_name)
  if not is_word(s, name.pos, "in")
    return fail(s, name.pos, "oczekiwano `in`")
  list = try expr(s, name.pos + 1)
  body = try block(s, list.pos)
  return StmtAt(step: ForStmt(name: name.name, list: list.expr, body: body.steps, line: line), pos: body.pos)

fn match_stmt(s: Source, start: Int, line: Int) -> StmtAt | Diag
  first = try expr(s, start)
  var subjects = [first.expr]
  var pos = first.pos
  while is_mark(s, pos, ",")
    subject = try expr(s, pos + 1)
    subjects = subjects + [subject.expr]
    pos = subject.pos
  pos = try line_end_at(s, pos)
  if kind(s, pos) is not Indent
    return fail(s, pos, "oczekiwano gałęzi `match` z wcięciem")
  pos = skip_lines(s, pos + 1)
  var arms = []
  while not ends_block(s, pos)
    arm = try arm(s, pos)
    arms = arms + [arm.arm]
    pos = skip_lines(s, arm.pos)
  return StmtAt(step: MatchStmt(subjects: subjects, arms: arms, line: line), pos: after_block(s, pos))

fn arm(s: Source, start: Int) -> ArmAt | Diag
  first = try pattern(s, start)
  var patterns = [first.pattern]
  var pos = first.pos
  while is_mark(s, pos, ",")
    next = try pattern(s, pos + 1)
    patterns = patterns + [next.pattern]
    pos = next.pos
  pos = try expect(s, pos, "=>")
  line = line_at(s, start)
  if kind(s, pos) is Newline
    body = try block(s, pos)
    return ArmAt(arm: Arm(patterns: patterns, body: body.steps, line: line), pos: body.pos)
  step = try stmt(s, pos)
  return ArmAt(arm: Arm(patterns: patterns, body: [step.step], line: line), pos: step.pos)

fn pattern(s: Source, start: Int) -> PatternAt | Diag
  token = peek(s, start)
  if token.kind is Quoted
    return PatternAt(pattern: TextPattern(text: token.text), pos: start + 1)
  if is_mark(s, start, "[")
    var items = []
    var pos = start + 1
    while not is_mark(s, pos, "]")
      item = try pattern(s, pos)
      items = items + [item.pattern]
      pos = try comma_or(s, item.pos, "]")
    return PatternAt(pattern: ListPattern(items: items), pos: pos + 1)
  if token.kind is not Word
    return fail(s, start, "oczekiwano wzorca, jest " + show(s, start))
  if token.text == "_"
    return PatternAt(pattern: AnyPattern, pos: start + 1)
  name = try lib_name(s, NameAt(name: token.text, pos: start + 1))
  if not (starts_upper(name.name) || contains(name.name, "."))
    return PatternAt(pattern: BindPattern(name: name.name), pos: name.pos)
  bind = peek(s, name.pos)
  if bind.kind is Word
    return PatternAt(pattern: NamePattern(name: name.name, bind: Named(name: bind.text)), pos: name.pos + 1)
  return PatternAt(pattern: NamePattern(name: name.name, bind: NoName), pos: name.pos)

// ---- Wyrażenia, od najniższego priorytetu ----

// Id wyrażenia to id jego tokenu: nazwy, literału, operatora, kropki albo nawiasu, który otwiera argumenty.

fn expr(s: Source, pos: Int) -> ExprAt | Diag
  name = peek(s, pos)
  if name.kind is not Word || not is_mark(s, pos + 1, "=>") || is_keyword(name.text)
    return or_expr(s, pos)
  id = peek(s, pos + 1).id
  if opens_block(s, pos + 2) || kind(s, pos + 2) is Indent
    steps = try block(s, pos + 2)
    lambda = Lambda(param: name.text, body: BlockBody(steps: steps.steps))
    return ExprAt(expr: Expr(kind: lambda, line: name.line, id: id), pos: steps.pos)
  value = try expr(s, pos + 2)
  lambda = Lambda(param: name.text, body: ExprBody(value: value.expr))
  return ExprAt(expr: Expr(kind: lambda, line: name.line, id: id), pos: value.pos)

// Wyrażenie, którego operator stoi w miejscu pos.
fn made(s: Source, pos: Int, kind: ExprKind, line: Int, after: Int) -> ExprAt
  return ExprAt(expr: Expr(kind: kind, line: line, id: peek(s, pos).id), pos: after)

// left kończy się na operatorze.
fn binary(s: Source, left: ExprAt, right: ExprAt) -> ExprAt
  kind = Binary(op: peek(s, left.pos).text, left: left.expr, right: right.expr)
  return made(s, left.pos, kind, left.expr.line, right.pos)

fn or_expr(s: Source, start: Int) -> ExprAt | Diag
  var left = try and_expr(s, start)
  while is_mark(s, left.pos, "||")
    left = binary(s, left, try and_expr(s, left.pos + 1))
  if is_word(s, left.pos, "or")
    return fail(s, left.pos, "`or` stoi tylko po `as Typ`; lub logiczne to `||`")
  return left

fn and_expr(s: Source, start: Int) -> ExprAt | Diag
  var left = try not_expr(s, start)
  while is_mark(s, left.pos, "&&")
    left = binary(s, left, try not_expr(s, left.pos + 1))
  return left

fn not_expr(s: Source, start: Int) -> ExprAt | Diag
  if not is_word(s, start, "not")
    return compare_expr(s, start)
  value = try not_expr(s, start + 1)
  return made(s, start, NotOp(value: value.expr), line_at(s, start), value.pos)

fn compare_expr(s: Source, start: Int) -> ExprAt | Diag
  left = try as_expr(s, start)
  if is_one_of(s, left.pos, ["==", "!=", "<=", ">=", "<", ">"])
    return binary(s, left, try as_expr(s, left.pos + 1))
  if not is_word(s, left.pos, "is")
    return left
  negated = is_word(s, left.pos + 1, "not")
  var pos = left.pos + 1
  if negated
    pos = pos + 1
  shape = try type_expr(s, pos)
  return made(s, left.pos, IsType(value: left.expr, shape: shape.shape, negated: negated), left.expr.line, shape.pos)

fn is_one_of(s: Source, pos: Int, marks: List<String>) -> Bool
  token = peek(s, pos)
  return token.kind is Mark && contains(marks, token.text)

fn as_expr(s: Source, start: Int) -> ExprAt | Diag
  var value = try sum_expr(s, start)
  while is_word(s, value.pos, "as") || is_word(s, value.pos, "with")
    if is_word(s, value.pos, "as")
      value = try as_type(s, value)
    else
      value = try with_fields(s, value)
  return value

// `as Typ` albo `as Typ or …`.
fn as_type(s: Source, value: ExprAt) -> ExprAt | Diag
  shape = try type_expr(s, value.pos + 1)
  plain = AsType(value: value.expr, shape: shape.shape, alt: NoAlt)
  if not is_word(s, shape.pos, "or")
    return made(s, value.pos, plain, value.expr.line, shape.pos)
  alt = try alternative(s, shape.pos + 1)
  return made(s, value.pos, (plain with alt: alt.alt), value.expr.line, alt.pos)

fn alternative(s: Source, pos: Int) -> AltAt | Diag
  if is_word(s, pos, "return")
    if ends_line(s, pos + 1) || is_mark(s, pos + 1, ")")
      return AltAt(alt: ReturnAlt(value: NoExpr), pos: pos + 1)
    result = try expr(s, pos + 1)
    return AltAt(alt: ReturnAlt(value: result.expr), pos: result.pos)
  if opens_block(s, pos)
    steps = try block(s, pos)
    return AltAt(alt: BlockAlt(steps: steps.steps), pos: steps.pos)
  value = try or_value(s, pos)
  return AltAt(alt: ValueAlt(value: value.expr), pos: value.pos)

// Wartość po `or`: jedna, także z `not`, `-` albo `try` z przodu i z dalszym `as Typ or …`. Działanie
// wymaga nawiasu, bo `x as Int or 0 + 1` czyta się dwojako.
fn or_value(s: Source, start: Int) -> ExprAt | Diag
  if is_mark(s, start + 1, "=>")
    return expr(s, start)
  var pos = start
  while is_word(s, pos, "not")
    pos = pos + 1
  first = try unary(s, pos)
  var value = first
  while is_word(s, value.pos, "as")
    value = try as_type(s, value)
  while pos > start
    pos = pos - 1
    value = made(s, pos, NotOp(value: value.expr), line_at(s, pos), value.pos)
  // Po `as Typ` działanie na liczbach i tak nie pasuje do składni.
  sum = value.pos == first.pos && is_one_of(s, value.pos, ["+", "-", "*", "/", "%"])
  test = is_one_of(s, value.pos, ["==", "!=", "<=", ">=", "<", ">", "&&", "||"])
  if not (sum || test || is_word(s, value.pos, "is") || is_word(s, value.pos, "with"))
    return value
  whole = try expr(s, start)
  return fail(s, start, or_message(whole.expr, value.expr))

fn with_fields(s: Source, value: ExprAt) -> ExprAt | Diag
  var fields = []
  var pos = value.pos
  // Kolejne pole tylko wtedy, gdy po przecinku stoi `nazwa:`.
  while pos == value.pos || (is_mark(s, pos, ",") && kind(s, pos + 1) is Word && is_mark(s, pos + 2, ":"))
    name = try name_at(s, pos + 1)
    field = try expr(s, try expect(s, name.pos, ":"))
    fields = fields + [WithField(name: name.name, value: field.expr)]
    pos = field.pos
  return made(s, value.pos, WithFields(value: value.expr, fields: fields), value.expr.line, pos)

fn sum_expr(s: Source, start: Int) -> ExprAt | Diag
  var left = try product_expr(s, start)
  while is_mark(s, left.pos, "+") || is_mark(s, left.pos, "-")
    left = binary(s, left, try product_expr(s, left.pos + 1))
  return left

fn product_expr(s: Source, start: Int) -> ExprAt | Diag
  var left = try unary(s, start)
  while is_mark(s, left.pos, "*") || is_mark(s, left.pos, "/") || is_mark(s, left.pos, "%")
    left = binary(s, left, try unary(s, left.pos + 1))
  return left

fn unary(s: Source, start: Int) -> ExprAt | Diag
  if is_mark(s, start, "-")
    value = try unary(s, start + 1)
    return made(s, start, Negate(value: value.expr), line_at(s, start), value.pos)
  if is_word(s, start, "try")
    value = try unary(s, start + 1)
    return made(s, start, TryOp(value: value.expr), line_at(s, start), value.pos)
  return postfix(s, start)

fn postfix(s: Source, start: Int) -> ExprAt | Diag
  var value = try primary(s, start)
  while is_mark(s, value.pos, "(") || is_mark(s, value.pos, ".")
    if is_mark(s, value.pos, "(")
      value = try call(s, value)
    else
      value = try member(s, value)
  pos = value.pos
  if is_mark(s, pos, "[") && pos > 0 && line_at(s, pos - 1) == line_at(s, pos)
    return fail(s, pos, "nie ma indeksowania [ ]: element listy albo bajt daje at(xs, i), a wpis słownika get(m, k); zmienia je xs = replace_at(xs, i, x) i m = put(m, k, v)")
  return value

fn call(s: Source, callee: ExprAt) -> ExprAt | Diag
  match callee.expr.kind
    Ident name =>
      args = try args(s, callee.pos + 1)
      return made(s, callee.pos, Call(name: name.name, args: args.args), callee.expr.line, args.pos)
    _ => return fail(s, callee.pos, "wywołać można tylko funkcję po nazwie")

// Pole albo metoda po kropce.
fn member(s: Source, object: ExprAt) -> ExprAt | Diag
  name = try name_at(s, object.pos + 1)
  types = type_args(s, name.pos)
  if not is_mark(s, types.pos, "(")
    return made(s, object.pos, FieldOf(object: object.expr, name: name.name), object.expr.line, name.pos)
  args = try args(s, types.pos + 1)
  method = MethodCall(object: object.expr, name: name.name, types: types.types, args: args.args)
  return made(s, object.pos, method, line_at(s, object.pos), args.pos)

// Typy w `<…>(`. Gdy to nie one, `<` jest porównaniem i lista jest pusta.
fn type_args(s: Source, start: Int) -> TypesAt
  none = TypesAt(types: [], pos: start)
  if not is_mark(s, start, "<")
    return none
  var types = []
  var pos = start
  while pos == start || is_mark(s, pos, ",")
    match type_expr(s, pos + 1)
      TypeAt t =>
        types = types + [t.shape]
        pos = t.pos
      Diag => return none
  if is_mark(s, pos, ">") && is_mark(s, pos + 1, "(")
    return TypesAt(types: types, pos: pos + 1)
  return none

fn args(s: Source, start: Int) -> ArgsAt | Diag
  var found = []
  var pos = start
  while not is_mark(s, pos, ")")
    var name = NoName
    if kind(s, pos) is Word && is_mark(s, pos + 1, ":")
      given = try name_at(s, pos)
      name = Named(name: given.name)
      pos = pos + 2
    value = try expr(s, pos)
    found = found + [Arg(name: name, value: value.expr)]
    pos = try comma_or(s, value.pos, ")")
  return ArgsAt(args: found, pos: pos + 1)

fn primary(s: Source, start: Int) -> ExprAt | Diag
  token = peek(s, start)
  match token.kind
    Whole n => return made(s, start, IntLit(value: n.value), token.line, start + 1)
    Decimal => return made(s, start, DecLit(text: token.text), token.line, start + 1)
    Quoted => return made(s, start, StrLit(text: token.text), token.line, start + 1)
    Markup m =>
      parts = try markup_parts(s, m.pieces)
      return made(s, start, HtmlLit(parts: parts), token.line, start + 1)
    Word =>
      if token.text == "true" || token.text == "false"
        return made(s, start, BoolLit(value: token.text == "true"), token.line, start + 1)
      if not is_keyword(token.text)
        return made(s, start, Ident(name: token.text), token.line, start + 1)
    Mark =>
      if token.text == "["
        return list_expr(s, start)
      if token.text == "("
        inner = try expr(s, start + 1)
        return inner with pos: try expect(s, inner.pos, ")")
    _ => return no_expr(s, start)
  return no_expr(s, start)

fn list_expr(s: Source, start: Int) -> ExprAt | Diag
  var items = []
  var pos = start + 1
  while not is_mark(s, pos, "]")
    item = try expr(s, pos)
    items = items + [item.expr]
    pos = try comma_or(s, item.pos, "]")
  return made(s, start, ListLit(items: items), line_at(s, start), pos + 1)

fn no_expr(s: Source, pos: Int) -> Diag
  return fail(s, pos, "oczekiwano wyrażenia, jest " + show(s, pos) + expr_hint(s, pos))

fn expr_hint(s: Source, pos: Int) -> String
  if is_mark(s, pos, "{")
    return "; słownik tworzy empty_map(), a wpisy dodaje put(m, k, v)"
  if is_mark(s, pos, ".") && kind(s, pos + 1) is Whole | Decimal
    return "; przed kropką musi być cyfra, np. 0.5"
  if pos > 0 && is_mark(s, pos, "<") && is_mark(s, pos - 1, "<")
    return "; bity przesuwa shift_left(a, n)"
  if pos > 0 && is_mark(s, pos, ">") && is_mark(s, pos - 1, ">")
    return "; bity przesuwa shift_right(a, n)"
  return ""

fn markup_parts(s: Source, pieces: List<Piece>) -> List<HtmlPart> | Diag
  var parts = []
  for piece in pieces
    match piece
      Plain p => parts = parts + [HtmlText(text: p.text)]
      Code c =>
        value = try parse_code(c, s.file)
        parts = parts + [HtmlValue(value: value)]
  return parts

fn parse_code(code: Code, file: String) -> Expr | Diag
  s = try lex(code.text, file, code.line, code.id, false)
  value = try expr(s, 0)
  end = skip_lines(s, value.pos)
  if kind(s, end) is not End
    return fail(s, end, "nadmiarowy tekst w wyrażeniu")
  return value.expr

// ---- Działanie po `or` ----

// Działanie whole zaczyna się od wartości one. Pokazuje dwa zapisy z nawiasami: jeden, w którym do `or` należy
// tylko one, np. `(… or 0) + 1`, i drugi z całym działaniem.
fn or_message(whole: Expr, one: Expr) -> String
  group = "(… or " + names.or_text(one) + ")"
  split = names.expr_text(split_or(whole, one, group))
  return "po `or` stoi jedna wartość, a działanie wymaga nawiasu: `" + split + "` albo `… or (" + names.expr_text(whole) + ")`"

// `not` obejmuje całe porównanie, a tu ma zostać przy samej wartości: `(… or not a) == b`.
fn split_or(whole: Expr, one: Expr, group: String) -> Expr
  match whole.kind, one.kind
    NotOp w, NotOp o => return split_or(w.value, o.value, group)
    _, _ => return regroup(whole, names.expr_text(one), group)

fn regroup(expr: Expr, first: String, group: String) -> Expr
  if names.expr_text(expr) == first
    return expr with kind: Ident(name: group)
  match expr.kind
    Binary b => return expr with kind: (b with left: regroup(b.left, first, group))
    IsType i => return expr with kind: (i with value: regroup(i.value, first, group))
    AsType a => return expr with kind: (a with value: regroup(a.value, first, group))
    WithFields w => return expr with kind: (w with value: regroup(w.value, first, group))
    _ => return expr

// ---- Tokeny ----

fn peek(s: Source, pos: Int) -> Token
  last = len(s.tokens) - 1
  if pos > last
    return at(s.tokens, last)
  return at(s.tokens, pos)

fn kind(s: Source, pos: Int) -> TokenKind
  return peek(s, pos).kind

fn line_at(s: Source, pos: Int) -> Int
  if pos >= len(s.tokens)
    return 0
  return at(s.tokens, pos).line

fn is_mark(s: Source, pos: Int, text: String) -> Bool
  token = peek(s, pos)
  return token.kind is Mark && token.text == text

fn is_word(s: Source, pos: Int, text: String) -> Bool
  token = peek(s, pos)
  return token.kind is Word && token.text == text

fn is_keyword(name: String) -> Bool
  words = ["fn", "type", "return", "match", "if", "else", "for", "while", "in", "var", "try", "as", "or", "is", "not", "with"]
  return contains(words, name) || name == "true" || name == "false"

fn name_at(s: Source, pos: Int) -> NameAt | Diag
  token = peek(s, pos)
  if token.kind is Word && not is_keyword(token.text)
    return NameAt(name: token.text, pos: pos + 1)
  return fail(s, pos, "oczekiwano nazwy, jest " + show(s, pos))

fn expect(s: Source, pos: Int, text: String) -> Int | Diag
  if is_mark(s, pos, text)
    return pos + 1
  return fail(s, pos, "oczekiwano `" + text + "`, jest " + show(s, pos))

// Po elemencie listy: miejsce po przecinku albo na nawiasie, który ją zamyka.
fn comma_or(s: Source, pos: Int, close: String) -> Int | Diag
  if is_mark(s, pos, ",")
    return pos + 1
  after = try expect(s, pos, close)
  return after - 1

fn skip_lines(s: Source, start: Int) -> Int
  var pos = start
  while kind(s, pos) is Newline
    pos = pos + 1
  return pos

fn opens_block(s: Source, pos: Int) -> Bool
  return kind(s, pos) is Newline && kind(s, pos + 1) is Indent

fn ends_block(s: Source, pos: Int) -> Bool
  return kind(s, pos) is Dedent | End

fn after_block(s: Source, pos: Int) -> Int
  if kind(s, pos) is Dedent
    return pos + 1
  return pos

fn ends_line(s: Source, pos: Int) -> Bool
  return kind(s, pos) is Newline | Dedent | End

fn line_end_at(s: Source, pos: Int) -> Int | Diag
  if kind(s, pos) is Newline
    return pos + 1
  if ends_line(s, pos)
    return pos
  return fail(s, pos, "oczekiwano końca linii, jest " + show(s, pos) + line_hint(s, pos))

// Po wyrażeniu, które kończy się blokiem (`or` z blokiem, lambda z blokiem), nie ma już końca linii.
fn stmt_end(s: Source, pos: Int) -> Int | Diag
  if pos <= len(s.tokens) && kind(s, pos - 1) is Dedent
    return pos
  return line_end_at(s, pos)

// Linia, na której kończy się przeczytany tekst. Newline i Dedent stoją już w linii następnego.
fn last_line(s: Source, end: Int) -> Int
  var pos = end - 1
  while pos >= 0
    if not (kind(s, pos) is Newline | Dedent)
      return peek(s, pos).end
    pos = pos - 1
  return 1

fn fail(s: Source, pos: Int, message: String) -> Diag
  return Diag(file: s.file, line: line_at(s, pos), message: message)

fn line_hint(s: Source, pos: Int) -> String
  if is_mark(s, pos, "|")
    return "; bity łączy bit_or(a, b), a warunki `||`"
  if pos > 0 && kind(s, pos) is Word | Whole | Decimal | Quoted && kind(s, pos - 1) is Word
    before = peek(s, pos - 1).text
    if names.builtin_fn(before) is not NoKey
      return "; wywołanie funkcji ma nawiasy: " + before + "(…)"
  return ""

fn show(s: Source, pos: Int) -> String
  token = peek(s, pos)
  match token.kind
    Quoted => return "tekst " + names.quote(token.text)
    Markup => return "html\"...\""
    Note n => return "`" + n.word + "`"
    Newline => return "koniec linii"
    Indent => return "wcięcie"
    Dedent => return "koniec bloku"
    End => return "koniec pliku"
    _ => return "`" + token.text + "`"
