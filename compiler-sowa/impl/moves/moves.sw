// Analiza idzie od końca bloku i pamięta zmienne, które będą jeszcze czytane. W pętli za żywe uznaje
// wszystkie zmienne z jej ciała, poza `x = f(x)`, gdzie stara wartość x i tak znika. Gdy ostatni odczyt to
// pole (`x.f`), generator wyjmuje samo pole, a reszta rekordu znika razem ze zmienną. W
// `x with f: put(x.f, k, v)` pole f i tak dostanie nową wartość, więc jego ostatni odczyt też je wyjmuje,
// a reszta x zostaje (takes).

type Flow
  desc Przeniesienia zebrane od końca bloku i zmienne, które będą jeszcze czytane.

  moves: Moves
  live: Names

fn moved(e: Expr, known: Moves) -> Bool
  return has_key(known, 3 * e.id)

fn takes(e: Expr, known: Moves) -> Bool
  return has_key(known, 3 * e.id + 1)

fn takes_value(e: Expr, known: Moves) -> Bool
  return has_key(known, 3 * e.id + 2)

fn is_taken(r: Read, known: Moves) -> Bool
  return has_key(known, 3 * r.id) || has_key(known, 3 * r.id + 1) || has_key(known, 3 * r.id + 2)

fn body_moves(steps: List<Stmt>, known: Moves) -> Moves
  return block(steps, Flow(moves: known, live: empty_map()), empty_map()).moves

fn lambda_moves(body: LambdaBody, outer: Names, known: Moves) -> Moves
  match body
    ExprBody b =>
      flow = mark(b.value, Flow(moves: known, live: empty_map()), outer)
      return replaced(b.value, b.value, [], 0, flow.moves)
    BlockBody b => return block(b.steps, Flow(moves: known, live: empty_map()), outer).moves

// Zaznacza ostatnie odczyty w wyrażeniu, po którym będą czytane zmienne z after.live.
fn mark(e: Expr, after: Flow, outer: Names) -> Flow
  var known = after.moves
  var live = after.live
  // Zmienne x z przeniesionego `x with f: …` i ich pola f, których ostatni odczyt przed x wyjmuje pole.
  var open = empty_map()
  var wanted = empty_map()
  for r in reads(e).reverse()
    match r.field
      NoName => open = drop_key(open, r.name)
      Named f =>
        field = field_key(r.name, f.name)
        if has_key(open, r.name) && has_key(wanted, field)
          wanted = drop_key(wanted, field)
          if r.movable
            known = put(known, 3 * r.id + 1, true)
    if r.movable && not r.brief && not has_key(outer, r.name) && not has_key(live, r.name)
      known = put(known, 3 * r.id, true)
      for f in r.over
        open = put(open, r.name, true)
        wanted = put(wanted, field_key(r.name, f.name), true)
    live = put(live, r.name, true)
  return Flow(moves: known, live: live)

fn block(steps: List<Stmt>, after: Flow, outer: Names) -> Flow
  var flow = after
  var i = len(steps)
  while i > 0
    i = i - 1
    s = at(steps, i)
    flow = statement(s, flow, outer)
    match s
      SetStmt x => flow = flow with moves: replaced(x.value, x.value, steps, i, flow.moves)
      ReturnStmt x => flow = flow with moves: replaced_maybe(x.value, steps, i, flow.moves)
      _ => _ = i
  return flow

fn statement(s: Stmt, after: Flow, outer: Names) -> Flow
  match s
    SetStmt x => return mark(x.value, (after with live: drop_key(after.live, x.name)), outer)
    ExprStmt x => return mark(x.value, after, outer)
    ReturnStmt x =>
      match x.value
        NoExpr => return after with live: empty_map()
        Expr e => return mark(e, (after with live: empty_map()), outer)
    IfStmt x =>
      // Najpierw live, żeby after przeszło do gałęzi bez kopiowania moves.
      live = after.live
      then = block(x.then, after, outer)
      both = then.live
      other = block(steps_of(x.otherwise), Flow(moves: then.moves, live: live), outer)
      return mark(x.cond, (other with live: union(both, other.live)), outer)
    WhileStmt x =>
      start = union(after.live, expr_names(x.cond))
      live = union(start, needed(x.body, start))
      return block(x.body, (after with live: live), outer) with live: live
    ForStmt x =>
      live = union(after.live, needed(x.body, after.live))
      return mark(x.list, (block(x.body, (after with live: live), outer) with live: live), outer)
    MatchStmt x =>
      next = after.live
      var flow = after
      var live = empty_map()
      for a in x.arms
        flow = block(a.body, (flow with live: next), outer)
        live = union(live, flow.live)
      for e in x.subjects
        live = union(live, expr_names(e))
      return flow with live: live

// Dopisuje mniejszy zbiór do większego, bo żywych zmiennych bywa dużo.
fn union(a: Names, b: Names) -> Names
  if len(a) < len(b)
    return add_names(b, a)
  return add_names(a, b)

fn add_names(all: Names, more: Names) -> Names
  var found = all
  for name in keys(more)
    found = put(found, name, true)
  return found

// Zmienne czytane w bloku albo po nim (after), zanim blok nada im nową wartość. Na końcu obrotu pętli
// potrzebne są te z następnego obrotu, więc zmienną ustawianą na początku obrotu można przenieść.
fn needed(steps: List<Stmt>, after: Names) -> Names
  var live = after
  for s in steps.reverse()
    match s
      SetStmt x => live = union(drop_key(live, x.name), expr_names(x.value))
      ExprStmt x => live = union(live, expr_names(x.value))
      ReturnStmt x => live = names_of(add_maybe(x.value, anywhere(), pinned(), []))
      IfStmt x =>
        both = union(needed(x.then, live), needed(steps_of(x.otherwise), live))
        live = union(both, expr_names(x.cond))
      _ => live = union(live, names_of(block_reads([s])))
  return live

// `put(m, k, E)` zastępuje wartość spod k, więc jedyny odczyt m przed nim, `get(m, k)` w E albo we
// wcześniejszej instrukcji bloku, wyjmuje ją ze słownika. Bez tego lista albo słownik w słowniku
// kopiowałyby się przy każdej zmianie. top to całe wyrażenie instrukcji, a przed nią stoi count
// pierwszych instrukcji ze steps.
fn replaced(top: Expr, e: Expr, steps: List<Stmt>, count: Int, known: Moves) -> Moves
  match e.kind
    WithFields w =>
      var all = known
      for f in w.fields
        all = replaced(top, f.value, steps, count, all)
      return all
    Call c =>
      if c.name != "put" || len(c.args) != 3
        return known
      changed = replaced_value(top, at(c.args, 0).value, at(c.args, 1).value, steps, count, known)
      return replaced(top, at(c.args, 2).value, steps, count, changed)
    _ => return known

fn replaced_maybe(e: MaybeExpr, steps: List<Stmt>, count: Int, known: Moves) -> Moves
  match e
    NoExpr => return known
    Expr x => return replaced(x, x, steps, count, known)

// Słownik, który zmienia put: zmienna albo jej pole.
type Changed
  name: String
  field: MaybeName

type MaybeChanged = Unchanged | Changed

fn changed_map(m: Expr, known: Moves) -> MaybeChanged
  match m.kind
    Ident v =>
      if moved(m, known)
        return Changed(name: v.name, field: NoName)
    _ =>
      match var_field(m)
        VarField v =>
          if takes(m, known) || moved(m, known)
            return Changed(name: v.name, field: Named(name: v.field))
        NoVarField => return Unchanged
  return Unchanged

fn replaced_value(top: Expr, m: Expr, key: Expr, steps: List<Stmt>, count: Int, known: Moves) -> Moves
  match changed_map(m, known)
    Changed c =>
      if not same_key(key, key)
        return known
      var before = []
      var found = false
      for r in reads(top)
        found = found || r.id == m.id
        if not found && touches(r, c)
          before = before + [r]
      if len(before) == 0
        return value_before(steps, count, c, key, known)
      return take_value(before, key, known)
    Unchanged => return known

// Jedyny odczyt słownika to `get(m, key)`, więc wyjmuje wartość.
fn take_value(found: List<Read>, key: Expr, known: Moves) -> Moves
  if len(found) != 1
    return known
  r = at(found, 0)
  match r.by
    Expr k =>
      if same_key(k, key)
        return put(known, 3 * r.id + 2, true)
      return known
    NoExpr => return known

fn value_before(steps: List<Stmt>, count: Int, changed: Changed, key: Expr, known: Moves) -> Moves
  used = expr_names(key)
  var i = count
  while i > 0
    i = i - 1
    s = at(steps, i)
    set = assigned([s])
    if has_key(set, changed.name) || len(keys(used).filter(n => has_key(set, n))) > 0
      return known
    found = statement_reads(s).filter(r => touches(r, changed))
    if len(found) > 0
      taken = take_value(found, key, known)
      match s
        IfStmt x =>
          then = value_before(x.then, len(x.then), changed, key, taken)
          other = steps_of(x.otherwise)
          return value_before(other, len(other), changed, key, then)
        _ => return taken
  return known

fn statement_reads(s: Stmt) -> List<Read>
  match s
    SetStmt x => return reads(x.value)
    _ => return block_reads([s])

// Czy to odczyt tej samej zmiennej albo tego samego jej pola.
fn touches(r: Read, changed: Changed) -> Bool
  if r.name != changed.name
    return false
  match r.field, changed.field
    Named a, Named b => return a.name == b.name
    _, _ => return true

// Ten sam klucz w get i put: zmienna, jej pole albo tekst.
fn same_key(a: Expr, b: Expr) -> Bool
  match a.kind, b.kind
    Ident x, Ident y => return x.name == y.name
    StrLit x, StrLit y => return x.text == y.text
    _, _ => return var_field(a) is VarField && var_field(a) == var_field(b)

fn taken_in(e: Expr, name: String, known: Moves) -> Bool
  return len(taken_reads(reads(e), name, known)) > 0

fn taken_any(steps: List<Stmt>, name: String, known: Moves) -> Bool
  return len(taken_reads(block_reads(steps), name, known)) > 0

fn taken_reads(found: List<Read>, name: String, known: Moves) -> List<Read>
  return found.filter(r => r.name == name && is_taken(r, known))

fn assigned(steps: List<Stmt>) -> Names
  var found = empty_map()
  for s in all_sets(steps, [])
    found = put(found, s.name, true)
  return found

type Set
  name: String
  value: Expr

fn all_sets(steps: List<Stmt>, found: List<Set>) -> List<Set>
  var all = found
  for s in steps
    match s
      SetStmt x => all = all + [Set(name: x.name, value: x.value)]
      IfStmt x => all = all_sets(steps_of(x.otherwise), all_sets(x.then, all))
      WhileStmt x => all = all_sets(x.body, all)
      ForStmt x => all = all_sets(x.body, all)
      MatchStmt x =>
        for a in x.arms
          all = all_sets(a.body, all)
      _ => _ = s
  return all

// Czy któryś odczyt zmiennej name w bloku przenosi całą wartość.
fn moved_any(found: List<Read>, name: String, known: Moves) -> Bool
  return len(found.filter(r => r.name == name && r.field is NoName && has_key(known, 3 * r.id))) > 0

fn split_kept(steps: List<Stmt>, name: String, known: Moves) -> Bool
  return len(taken_reads(block_reads(steps), name, known).filter(r => r.field is Named && r.goal is not Out)) > 0

fn lent_to(steps: List<Stmt>, name: String, known: Moves) -> MaybeLent
  var args = []
  for r in taken_reads(block_reads(steps), name, known)
    match r.goal
      GoalArg g => args = args + [g.arg]
      Owner => return Kept
      _ => _ = r
  return Lent(args: args)

fn keep_one(steps: List<Stmt>, name: String, known: Moves) -> Moves
  var left = known
  for r in block_reads(steps)
    if r.name == name
      if r.field is NoName
        left = drop_key(left, 3 * r.id)
      else if r.goal is Out
        left = drop_key(drop_key(drop_key(left, 3 * r.id), 3 * r.id + 1), 3 * r.id + 2)
  return left

fn ref_lets(steps: List<Stmt>, known: Moves) -> List<Int>
  sets = all_sets(steps, [])
  found = block_reads(steps)
  var times = empty_map()
  for s in sets
    times = put(times, s.name, (get(times, s.name) as Int or 0) + 1)
  var out = []
  for s in sets
    match element_of(s.value)
      Named list =>
        fixed = get(times, s.name) == 1 && not has_key(times, list.name)
        if fixed && not moved_any(found, s.name, known) && not moved_any(found, list.name, known)
          out = out + [s.value.id]
      NoName => _ = s
  return out

// Zmienna xs z `at(xs, i)`.
fn element_of(e: Expr) -> MaybeName
  match e.kind
    Call c =>
      if c.name != "at" || len(c.args) != 2 || len(c.args.filter(a => a.name is Named)) > 0
        return NoName
      match at(c.args, 0).value.kind
        Ident v => return Named(name: v.name)
        _ => return NoName
    _ => return NoName

// Odczyty zmiennych w wyrażeniu, w kolejności liczenia. Odczyt zmiennej nie ma skutków ubocznych, więc
// w liście argumentów generator liczy najpierw argumenty, które nie są samą zmienną, a zmienne na końcu.

type Goal = Owner | Reader | GoalArg(arg: LentArg) | Out
  desc
    Dokąd idzie wartość zmiennej. Reader (porównanie, for) nie potrzebuje jej na własność, a GoalArg tylko
    wtedy, gdy funkcja nie pożycza parametru. Out: pole zmiennej idzie wprost do zwracanego rekordu.

type Read
  desc Odczyt zmiennej name albo jej pola field; id to numer wyrażenia, razem z polem.

  name: String
  field: MaybeName
  id: Int
  movable: Bool
  // Zmienna przed `with`: pola, które dostaną nowe wartości.
  over: List<WithField>
  // Słownik czytany przez get: klucz.
  by: MaybeExpr
  goal: Goal
  // Odczyt tylko na chwilę: porównanie albo funkcja, która czyta przez odwołanie.
  brief: Bool

type Place
  desc Co dzieje się z wartością wyrażenia. fixed: zmiennej w tym miejscu nie wolno przenieść.

  goal: Goal
  brief: Bool
  fixed: Bool
  over: List<WithField>
  by: MaybeExpr
  returned: Bool

type Around
  desc
    Co ogranicza wszystkie odczyty w wyrażeniu. pinned: nic nie wolno przenieść (lambda, warunek typu, blok).
    held: zmienne `x` i pola `x f`, których wartość czeka na to wyrażenie, więc nie wolno mu ich wyjąć.
    Gdy pinned, held zostaje puste, bo niczego już nie zmienia.

  pinned: Bool
  held: List<String>

type Placed
  value: Expr
  place: Place

type MaybeVarField = NoVarField | VarField(name: String, field: String)

fn reads(e: Expr) -> List<Read>
  return add_reads(e, anywhere(), Around(pinned: false, held: []), [])

fn block_reads(steps: List<Stmt>) -> List<Read>
  return add_block(steps, pinned(), [])

fn anywhere() -> Place
  return Place(goal: Owner, brief: false, fixed: false, over: [], by: NoExpr, returned: false)

fn pinned() -> Around
  return Around(pinned: true, held: [])

// Te funkcje czytają argument przez odwołanie.
fn by_ref(name: String) -> Bool
  found = ["len", "at", "join", "contains", "starts_with", "trim", "split", "chars", "lower", "upper", "remove", "drop_prefix",
    "only_digits", "get", "has_key", "keys", "values"]
  return contains(found, name)

fn is_var(e: Expr) -> Bool
  return e.kind is Ident

// `x.f` jako zmienna i pole.
fn var_field(e: Expr) -> MaybeVarField
  match e.kind
    FieldOf f =>
      match f.object.kind
        Ident v => return VarField(name: v.name, field: f.name)
        _ => return NoVarField
    _ => return NoVarField

fn field_key(name: String, field: String) -> String
  return name + " " + field

fn args_order(items: List<Expr>) -> List<Int>
  var first = []
  var vars = []
  var i = 0
  for e in items
    if is_var(e)
      vars = vars + [i]
    else
      first = first + [i]
    i = i + 1
  return first + vars

// W `put(x.f, k, (get(x.f, k) as Int or 0) + 1)` ostatni ma być ten odczyt, który zmienia słownik. Tak samo
// w drop_key i replace_at.
fn call_order(name: String, items: List<Expr>) -> List<Int>
  order = args_order(items)
  if not contains(["put", "drop_key", "replace_at"], name) || len(items) == 0 || not (var_field(at(items, 0)) is VarField)
    return order
  others = order.filter(i => i != 0)
  return others.filter(i => not is_var(at(items, i))) + [0] + others.filter(i => is_var(at(items, i)))

fn right_first(left: Expr, right: Expr) -> Bool
  match left.kind, right.kind
    Ident v, ListLit _ => return has_key(expr_names(right), v.name)
    Ident v, Call c => return c.name == "bytes" && has_key(expr_names(right), v.name)
    _, _ => return false

fn with_field(around: Around, e: Expr) -> Around
  if around.pinned
    return around
  match var_field(e)
    VarField v => return around with held: around.held + [field_key(v.name, v.field)]
    NoVarField => return around

fn is_held(held: List<String>, name: String, field: String) -> Bool
  return len(held) > 0 && (contains(held, name) || contains(held, field_key(name, field)))

fn plain_items(values: List<Expr>) -> List<Placed>
  return values.map(e => Placed(value: e, place: anywhere()))

fn add_items(items: List<Placed>, order: List<Int>, around: Around, found: List<Read>) -> List<Read>
  var all = found
  var now = around
  for i in order
    item = at(items, i)
    all = add_reads(item.value, item.place, now, all)
    now = with_field(now, item.value)
  return all

fn add_list(items: List<Placed>, around: Around, found: List<Read>) -> List<Read>
  return add_items(items, args_order(items.map(i => i.value)), around, found)

// Zwykła funkcja. Funkcja o nazwie z wielkiej litery buduje rekord.
fn add_call(call: Call, place: Place, around: Around, found: List<Read>) -> List<Read>
  record = place.returned && syntax.starts_upper(call.name)
  var items = []
  var i = 0
  for a in call.args
    goal = arg_goal(a.value, LentArg(call: call.name, args: call.args, index: i), record)
    items = items + [Placed(value: a.value, place: (anywhere() with goal: goal))]
    i = i + 1
  return add_items(items, call_order(call.name, call.args.map(a => a.value)), around, found)

fn arg_goal(e: Expr, arg: LentArg, record: Bool) -> Goal
  if is_var(e)
    return GoalArg(arg: arg)
  return field_goal(e, record)

fn field_goal(e: Expr, record: Bool) -> Goal
  if record && var_field(e) is VarField
    return Out
  return Owner

fn add_by_ref(call: Call, around: Around, found: List<Read>) -> List<Read>
  values = call.args.map(a => a.value)
  var all = found
  var now = around
  for i in args_order(values)
    value = at(values, i)
    place = anywhere() with brief: true, fixed: is_var(value), by: get_key(call, i)
    all = add_reads(value, place, now, all)
    if i == 0
      now = with_field(now, value)
  return all

fn get_key(call: Call, index: Int) -> MaybeExpr
  if call.name == "get" && len(call.args) == 2 && index == 0
    return at(call.args, 1).value
  return NoExpr

fn add_binary(b: Binary, around: Around, found: List<Read>) -> List<Read>
  if b.op == "+" && right_first(b.left, b.right)
    return add_reads(b.left, anywhere(), around, add_reads(b.right, anywhere(), around, found))
  compares = contains(["==", "!=", "<", "<=", ">", ">="], b.op)
  left = add_reads(b.left, side(b.left, compares), around, found)
  return add_reads(b.right, side(b.right, compares), with_var(around, b.left), left)

fn side(e: Expr, compares: Bool) -> Place
  return anywhere() with goal: reader(e, compares), brief: compares

fn reader(e: Expr, only_reads: Bool) -> Goal
  if only_reads && is_var(e)
    return Reader
  return Owner

fn with_var(around: Around, e: Expr) -> Around
  match e.kind
    Ident v =>
      if around.pinned
        return around
      return around with held: around.held + [v.name]
    _ => return with_field(around, e)

fn add_reads(e: Expr, place: Place, around: Around, found: List<Read>) -> List<Read>
  match e.kind
    Ident v =>
      by = if_free(place.by, around.pinned)
      movable = not place.fixed && not around.pinned
      return found + [Read(name: v.name, field: NoName, id: e.id, movable: movable, over: place.over, by: by, goal: place.goal, brief: place.brief)]
    FieldOf f =>
      match f.object.kind
        Ident v =>
          stays = around.pinned || is_held(around.held, v.name, f.name)
          by = if_free(place.by, stays)
          return found + [Read(name: v.name, field: Named(name: f.name), id: e.id, movable: not stays, over: [], by: by, goal: place.goal, brief: place.brief)]
        _ => return add_reads(f.object, anywhere(), around, found)
    HtmlLit h =>
      var all = found
      for p in h.parts
        all = add_part(p, around, all)
      return all
    ListLit l => return add_list(plain_items(l.items), around, found)
    Call c =>
      if by_ref(c.name)
        return add_by_ref(c, around, found)
      return add_call(c, place, around, found)
    MethodCall m =>
      var all = add_list(plain_items([m.object] + m.args.map(a => a.value)), around, found)
      for t in m.types
        all = add_type(t, all)
      return all
    Binary b => return add_binary(b, around, found)
    NotOp x => return add_reads(x.value, anywhere(), around, found)
    Negate x => return add_reads(x.value, anywhere(), around, found)
    TryOp x => return add_reads(x.value, anywhere(), around, found)
    IsType x => return add_type(x.shape, add_reads(x.value, anywhere(), around, found))
    AsType x =>
      all = add_type(x.shape, add_reads(x.value, anywhere(), around, found))
      match x.alt
        NoAlt => return all
        ValueAlt a => return add_reads(a.value, anywhere(), pinned(), all)
        ReturnAlt a => return add_maybe(a.value, anywhere(), pinned(), all)
        BlockAlt a => return add_block(a.steps, pinned(), all)
    WithFields w =>
      base = Placed(value: w.value, place: (anywhere() with over: w.fields))
      fields = w.fields.map(f => Placed(value: f.value, place: (anywhere() with goal: field_goal(f.value, place.returned))))
      return add_list([base] + fields, around, found)
    Lambda l =>
      match l.body
        ExprBody b => return add_reads(b.value, anywhere(), pinned(), found)
        BlockBody b => return add_block(b.steps, pinned(), found)
    _ => return found

fn add_maybe(e: MaybeExpr, place: Place, around: Around, found: List<Read>) -> List<Read>
  match e
    NoExpr => return found
    Expr x => return add_reads(x, place, around, found)

fn add_part(part: HtmlPart, around: Around, found: List<Read>) -> List<Read>
  match part
    HtmlText _ => return found
    HtmlValue v => return add_reads(v.value, anywhere(), around, found)

fn if_free(by: MaybeExpr, stays: Bool) -> MaybeExpr
  if stays
    return NoExpr
  return by

fn add_block(steps: List<Stmt>, around: Around, found: List<Read>) -> List<Read>
  var all = found
  for s in steps
    match s
      SetStmt x => all = add_reads(x.value, anywhere(), around, all)
      ExprStmt x => all = add_reads(x.value, anywhere(), around, all)
      ReturnStmt x => all = add_maybe(x.value, (anywhere() with returned: true), around, all)
      IfStmt x =>
        all = add_block(x.then, around, add_reads(x.cond, anywhere(), around, all))
        all = add_block(steps_of(x.otherwise), around, all)
      WhileStmt x => all = add_block(x.body, around, add_reads(x.cond, anywhere(), around, all))
      ForStmt x =>
        place = anywhere() with goal: reader(x.list, true)
        all = add_block(x.body, around, add_reads(x.list, place, around, all))
      MatchStmt x =>
        for v in x.subjects
          all = add_reads(v, anywhere(), around, all)
        for a in x.arms
          all = add_block(a.body, around, all)
  return all

fn steps_of(body: MaybeBody) -> List<Stmt>
  match body
    NoBody => return []
    Body b => return b.steps

fn add_type(t: TypeExpr, found: List<Read>) -> List<Read>
  var all = found
  match t
    UnionType u =>
      for x in u.alts
        all = add_type(x, all)
    NamedType n =>
      for x in n.args
        all = add_type(x, all)
      all = add_cond(n.cond, all)
      for x in fields_of(n.fields)
        all = add_type(x.shape, all)
  return all

fn add_cond(cond: MaybeCond, found: List<Read>) -> List<Read>
  match cond
    NoCond => return found
    Cond c => return add_reads(c.test, anywhere(), pinned(), found)

fn fields_of(fields: MaybeFields) -> List<Field>
  match fields
    NoFields => return []
    Fields f => return f.list

fn names_of(found: List<Read>) -> Names
  var seen = empty_map()
  for r in found
    seen = put(seen, r.name, true)
  return seen

fn expr_names(e: Expr) -> Names
  return names_of(reads(e))

fn type_names(t: TypeExpr) -> Names
  return names_of(add_type(t, []))
