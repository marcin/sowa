// lower.rs:240
fn new_val(kind: Kind, at: At, tok: Int) -> Val
  return Val(kind: kind, at: at, tok: tok, konst: false, lo: -facts.max_safe(), hi: facts.max_safe(), raw: false, neg0: false)

fn never_val() -> Val
  return new_val(KNever, AtOperand(value: Imm(value: 0)), 0)

fn unit_val() -> Val
  return new_val(KDyn, AtNone, 0)

fn int_val(reg: Int) -> Val
  return new_val(KInt, AtOperand(value: InReg(reg: reg)), 0)

fn bool_val(reg: Int) -> Val
  return new_val(KBool, AtOperand(value: InReg(reg: reg)), 0) with lo: 0, hi: 1

fn num_val(n: Int) -> Val
  return new_val(KInt, AtOperand(value: Imm(value: n)), 0) with lo: n, hi: n

fn within(v: Val, lo: Int, hi: Int) -> Val
  return v with lo: lo, hi: hi

fn no_ret() -> RetTo
  return RetTo(kind: KDyn, at: AtNone, exit: 0, keep: 0, check: NoCheck, seen: [], got: KNever, key: 0)

fn no_scopes() -> Scopes
  return Scopes(names: empty_map(), names_at: empty_map(), last: empty_map(), hidden: empty_map(), vars: empty_map(), empty: empty_map(), count: 0, starts: [0])

// lower.rs:397
fn new_low(moved: moves.Moves) -> Low
  var g = Low(gen: new_gen(""), scopes: no_scopes(), ret: no_ret(), file: "", moved: moved, views: empty_map(), stay_expr: -1, stay_var: -1, tys: empty_map(), again: false, guessed: false, kinds: Kinds(count: 0, arms_at: empty_map(), arm_lists: [], with_name: empty_map(), known: empty_map(), by_name: empty_map()), data: new_data(), func_at: empty_map(), func_list: [], func_count: 0, type_at: empty_map(), type_list: [], type_count: 0, ty_ids: empty_map(), reps: empty_map(), boxes: empty_map(), envs: empty_map(), ones: empty_map(), rep_at: empty_map(), rep_list: [], rep_count: 0, rec_at: empty_map(), recs: [], jobs: [], todo: empty_map(), todo_count: 0, asked: empty_map(), odd: "")
  for k in [KDyn, KText, KBytes, KLines]
    n = g.rep_count
    g = new_rep((g with reps: put(g.reps, kind_key(k), n)), add_words(new_desc(), [n]))
  return g

fn cannot(s: Low, text: String) -> Low
  if s.odd != ""
    return s
  return s with odd: text

fn bug(s: Low, text: String) -> Low
  return cannot(s, "błąd kompilatora: " + text)

fn new_rep(s: Low, d: Desc) -> Low
  n = s.rep_count
  return keep_rep((s with rep_count: n + 1), n, d)

fn keep_rep(s: Low, id: Int, d: Desc) -> Low
  n = len(s.rep_list)
  return s with rep_at: put(s.rep_at, id, n), rep_list: s.rep_list + [d]

fn rep_desc(s: Low, id: Int) -> Desc
  match get(s.rep_at, id)
    Int i => return at(s.rep_list, i)
    NoKey => return new_desc()

fn new_type(s: Low, d: Desc) -> Low
  n = s.type_count
  return keep_type((s with type_count: n + 1), n, d)

fn keep_type(s: Low, id: Int, d: Desc) -> Low
  n = len(s.type_list)
  return s with type_at: put(s.type_at, id, n), type_list: s.type_list + [d]

fn type_desc(s: Low, id: Int) -> Desc
  match get(s.type_at, id)
    Int i => return at(s.type_list, i)
    NoKey => return new_desc()

fn keep_func(s: Low, id: Int, f: Func) -> Low
  n = len(s.func_list)
  return s with func_at: put(s.func_at, id, n), func_list: s.func_list + [f]

fn note_key(id: Int, part: Int) -> Int
  return 8 * (id + 1) + part

fn pattern_key(id: Int, arm: Int, n: Int) -> Int
  return -(1000 + id * 1000000 + arm * 1000 + n)

fn placed(shape: TypeExpr, place: String) -> PlacedType
  return PlacedType(shape: shape, place: place)

fn alts(t: PlacedType) -> List<PlacedType>
  match t.shape
    UnionType u => return numbered(u.alts, t.place)
    NamedType => return [t]

fn type_args(t: PlacedType) -> List<PlacedType>
  match t.shape
    NamedType n => return numbered(n.args, t.place)
    UnionType => return []

fn numbered(shapes: List<TypeExpr>, place: String) -> List<PlacedType>
  var out = []
  for s in shapes
    out = out + [placed(s, place + "." + to_string(len(out)))]
  return out

fn wide(high: Int, low: Int) -> Operand
  if high < 2097152
    return Imm(value: high * 4294967296 + low)
  return WideImm(high: high, low: low)

fn past(m: Memory, by: Int) -> Memory
  match m
    SlotAt a => return a with offset: a.offset + by
    RegAt a => return a with offset: a.offset + by
