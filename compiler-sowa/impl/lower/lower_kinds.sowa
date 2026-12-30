// lower.rs:98
fn is_scalar(k: Kind) -> Bool
  match k
    KInt => return true
    KFloat => return true
    KBool => return true
    KNever => return true
    KOne => return true
    _ => return false

// lower.rs:101
fn is_wide(k: Kind) -> Bool
  return k is KDyn || k is KText

fn is_rec(k: Kind) -> Bool
  return k is KRec

fn is_one(k: Kind) -> Bool
  return k is KOne

fn is_list(k: Kind) -> Bool
  return k is KList

fn is_union(k: Kind) -> Bool
  return k is KUnion

// lower.rs:104
fn size_of(k: Kind) -> Int
  match k
    KDyn => return 32
    KText => return 16
    _ => return 8

// lower.rs:112
fn step_of(k: Kind) -> Int
  if k is KBool
    return 1
  return size_of(k)

// lower.rs:115
fn cell_of(k: Kind) -> Size
  match k
    KBool => return SizeB
    KFloat => return SizeD
    _ => return SizeX

// lower.rs:142
fn item_kind(k: Kind) -> Kind
  match k
    KList l => return l.item
    _ => return KDyn

fn kind_key(k: Kind) -> String
  match k
    KNever => return "a"
    KDyn => return "b"
    KInt => return "c"
    KFloat => return "d"
    KBool => return "e"
    KText => return "f"
    KBytes => return "g"
    KLines => return "h"
    KList l => return "i" + kind_key(l.item)
    KRec r => return "j" + r.name
    KOne o => return "k" + o.name
    KUnion u => return "l" + pad_left(to_string(u.id), 9, "0")

// lower.rs:55
fn arms_of(u: Kinds, k: Kind) -> List<Kind>
  match k
    KUnion a => return arms_at(u, a.id)
    _ => return []

fn arms_at(u: Kinds, id: Int) -> List<Kind>
  match get(u.arms_at, id)
    Int i => return at(u.arm_lists, i)
    NoKey => return []

// lower.rs:58
fn has_arm(u: Kinds, union: Kind, k: Kind) -> Bool
  return contains(arms_of(u, union), k)

fn depth_of(u: Kinds, k: Kind) -> Int
  match k
    KList l => return 1 + depth_of(u, l.item)
    KUnion a =>
      if has_key(u.with_name, a.id)
        return 0
      var most = 0
      for arm in arms_at(u, a.id)
        n = depth_of(u, arm)
        if n > most
          most = n
      return most
    _ => return 0

// lower.rs:129
fn list_kind(u: Kinds, item: Kind) -> Kind
  if depth_of(u, item) >= 4
    return KDyn
  return KList(item: item)

// lower.rs:134
fn has_kind(u: Kinds, k: Kind, inner: Kind) -> Bool
  if k == inner
    return true
  match k
    KList l => return has_kind(u, l.item, inner)
    KUnion => return has_arm(u, k, inner)
    _ => return false

// lower.rs:212
fn fits(u: Kinds, a: Kind, b: Kind) -> Bool
  match a, b
    KList x, KList y => return x.item is KNever || fits(u, x.item, y.item)
    KRec, KUnion => return has_arm(u, b, a)
    KOne, KUnion => return has_arm(u, b, a)
    KUnion, KUnion =>
      if a == b
        return true
      arms = arms_of(u, a)
      return len(arms) > 0 && len(arms.filter(t => not has_arm(u, b, t))) == 0
    _, _ => return a == b

// Czy unia tych członów ma być wskaźnikiem.
// lower.rs:171
fn is_boxed(arms: List<Kind>) -> Bool
  for t in arms
    match t
      KRec => return true
      KList l =>
        if l.item is not KDyn && l.item is not KNever
          return true
      _ => _ = t
  return len(arms) > 1 && len(arms.filter(t => t is not KOne)) == 0

// Człony bez powtórzeń i bez unii w środku. Lista jest najwyżej jedna.
// lower.rs:176
fn flat_arms(s: Low, arms: List<Kind>) -> MadeKinds
  var g = s
  var out = []
  var list = KNever as Kind
  for t in arms
    for p in split_arm(g.kinds, t)
      if is_list(p)
        if is_list(list)
          j = join_kinds(g, list, p)
          list = j.value
          g = j.state
        else
          list = p
        if list is KDyn
          out = out + [list]
          list = KNever
      else
        out = out + [p]
  if is_list(list)
    out = out + [list]
  return MadeKinds(state: g, value: distinct(sort_by(out, k => kind_key(k))))

fn split_arm(u: Kinds, k: Kind) -> List<Kind>
  match k
    KNever => return []
    KUnion =>
      arms = arms_of(u, k)
      if len(arms) == 0
        return [KDyn]
      return arms
    _ => return [k]

// lower.rs:150
fn union_kind(s: Low, arms: List<Kind>) -> MadeKind
  f = flat_arms(s, arms)
  v = f.value
  g = f.state
  if len(v) == 1
    return MadeKind(state: g, value: at(v, 0))
  if not is_boxed(v) || len(v.filter(t => depth_of(g.kinds, t) > 4)) > 0
    return MadeKind(state: g, value: KDyn)
  key = join(v.map(t => kind_key(t)), "|")
  match get(g.kinds.known, key)
    Int id => return MadeKind(state: g, value: KUnion(id: id))
    NoKey =>
      id = g.kinds.count
      return MadeKind(state: (g with kinds: add_known(g.kinds, key, v)), value: KUnion(id: id))

fn add_known(u: Kinds, key: String, arms: List<Kind>) -> Kinds
  id = u.count
  return set_arms((u with count: id + 1, known: put(u.known, key, id)), id, arms)

fn set_arms(u: Kinds, id: Int, arms: List<Kind>) -> Kinds
  n = len(u.arm_lists)
  return u with arms_at: put(u.arms_at, id, n), arm_lists: u.arm_lists + [arms]

// lower.rs:225
fn join_kinds(s: Low, a: Kind, b: Kind) -> MadeKind
  if a is KNever
    return MadeKind(state: s, value: b)
  if b is KNever
    return MadeKind(state: s, value: a)
  if a is KDyn || b is KDyn
    return MadeKind(state: s, value: KDyn)
  if fits(s.kinds, b, a)
    return MadeKind(state: s, value: a)
  if fits(s.kinds, a, b)
    return MadeKind(state: s, value: b)
  match a, b
    KList x, KList y =>
      j = join_kinds(s, x.item, y.item)
      item = j.value
      g = j.state
      k = list_kind(g.kinds, item)
      return MadeKind(state: g, value: k)
    _, _ => return union_kind(s, [a, b])

// lower.rs:425 (txt)
fn text_desc(s: Low, text: String) -> MadeInt
  d = desc_text(s, new_desc(), text)
  words = d.value
  return put_desc(d.state, words)

// lower.rs:432
fn rep(c: Ctx, s: Low, k: Kind) -> MadeInt
  key = kind_key(k)
  match get(s.reps, key)
    Int id => return MadeInt(state: s, value: id)
    NoKey =>
      id = s.rep_count
      m = rep_words(c, (s with reps: put(s.reps, key, id), rep_count: id + 1), id, k)
      d = m.value
      return MadeInt(state: keep_rep(m.state, id, d), value: id)

fn rep_words(c: Ctx, s: Low, id: Int, k: Kind) -> MadeDesc
  match k
    KList l =>
      e = el(c, s, l.item)
      n = e.value
      return MadeDesc(state: e.state, value: add_words(new_desc(), [4, n]))
    KRec r =>
      var g = s
      var fs = []
      match fields(c, r.name)
        Fields f =>
          for x in f.list
            m = kind_of(c, g, x.shape)
            fs = fs + [LayoutField(name: x.name, kind: m.value, offset: 0)]
            g = m.state
        NoFields => g = bug(g, "rekord bez pól " + r.name)
      var number = 6
      if has_key(c.env.types, r.name)
        number = 5
      return layout(c, g, id, number, r.name, fs)
    KOne o =>
      m = one(s, o.name)
      n = m.value
      d = desc_text(m.state, add_words(new_desc(), [7]), o.name)
      words = d.value
      return MadeDesc(state: d.state, value: add_words(words, [n]))
    KUnion =>
      arms = arms_of(s.kinds, k)
      var g = s
      var d = add_words(new_desc(), [9, len(arms)])
      for t in arms
        r = arm_rep(c, g, t)
        d = add_words(d, [r.value])
        g = r.state
      return MadeDesc(state: g, value: d)
    _ => return MadeDesc(state: bug(s, "rodzaj bez opisu"), value: new_desc())

// lower.rs:468
fn fields(c: Ctx, name: String) -> MaybeFields
  match names.find_type(c.env, name)
    names.TypeEntry t =>
      match t.decl.body
        RecordBody r => return Fields(list: r.fields)
        Rhs => return NoFields
    NoKey =>
      match names.find_variant(c.env, name)
        names.VariantEntry v => return v.fields
        NoKey => return NoFields

// lower.rs:477
fn one(s: Low, name: String) -> MadeInt
  match get(s.ones, name)
    Int n => return MadeInt(state: s, value: n)
    NoKey =>
      n = len(s.ones)
      return MadeInt(state: (s with ones: put(s.ones, name, n)), value: n)

// lower.rs:482
fn arm_rep(c: Ctx, s: Low, k: Kind) -> MadeInt
  if is_rec(k) || is_one(k)
    return rep(c, s, k)
  key = kind_key(k)
  match get(s.boxes, key)
    Int id => return MadeInt(state: s, value: id)
    NoKey =>
      id = s.rep_count
      e = el(c, (s with boxes: put(s.boxes, key, id), rep_count: id + 1), k)
      n = e.value
      return MadeInt(state: keep_rep(e.state, id, add_words(new_desc(), [8, n])), value: id)

// lower.rs:500
fn layout(c: Ctx, s: Low, id: Int, number: Int, name: String, fs: List<LayoutField>) -> MadeDesc
  var next = 16
  for f in fs
    if is_wide(f.kind)
      next = next + size_of(f.kind)
  var wide_at = 16
  var small_at = next
  var out = []
  for f in fs
    if is_wide(f.kind)
      out = out + [f with offset: wide_at]
      wide_at = wide_at + size_of(f.kind)
    else
      out = out + [f with offset: small_at]
      small_at = small_at + size_of(f.kind)
  size = (small_at + 15) / 16 * 16
  t = desc_text(keep_layout(s, id, Layout(fields: out, size: size)), add_words(new_desc(), [number]), name)
  var d = add_words(t.value, [size, len(out)])
  var g = t.state
  for f in out
    e = el(c, g, f.kind)
    n = e.value
    m = desc_text(e.state, d, f.name)
    d = add_words(m.value, [n, f.offset])
    g = m.state
  return MadeDesc(state: g, value: d)

fn keep_layout(s: Low, id: Int, l: Layout) -> Low
  n = len(s.recs)
  return s with rec_at: put(s.rec_at, id, n), recs: s.recs + [l]

// lower.rs:519
fn rec_layout(c: Ctx, s: Low, k: Kind) -> MadeLayout
  r = rep(c, s, k)
  id = r.value
  g = r.state
  l = layout_at(g, id)
  return MadeLayout(state: g, value: l)

fn layout_at(s: Low, id: Int) -> Layout
  match get(s.rec_at, id)
    Int i => return at(s.recs, i)
    NoKey => return Layout(fields: [], size: 0)

// lower.rs:524
fn el(c: Ctx, s: Low, k: Kind) -> MadeInt
  match k
    KInt => return MadeInt(state: s, value: 0)
    KNever => return MadeInt(state: s, value: 0)
    KFloat => return MadeInt(state: s, value: 1)
    KBool => return MadeInt(state: s, value: 2)
    _ =>
      r = rep(c, s, k)
      id = r.value
      return MadeInt(state: r.state, value: 16 + id)

// lower.rs:534
fn kind_of(c: Ctx, s: Low, shape: TypeExpr) -> MadeKind
  return kind_in(c, s, shape, 0)

// lower.rs:537
fn kind_in(c: Ctx, s: Low, shape: TypeExpr, depth: Int) -> MadeKind
  if depth > 20
    return MadeKind(state: s, value: KDyn)
  match shape
    UnionType u =>
      if len(u.alts) == 1
        return kind_in(c, s, at(u.alts, 0), depth)
      ks = kinds_in(c, s, u.alts, depth + 1)
      arms = ks.value
      return union_kind(ks.state, arms)
    NamedType n => return kind_named(c, s, n.name, n.args, depth)

fn kinds_in(c: Ctx, s: Low, shapes: List<TypeExpr>, depth: Int) -> MadeKinds
  var g = s
  var out = []
  for t in shapes
    m = kind_in(c, g, t, depth)
    out = out + [m.value]
    g = m.state
  return MadeKinds(state: g, value: out)

fn kind_named(c: Ctx, s: Low, name: String, args: List<TypeExpr>, depth: Int) -> MadeKind
  match name
    "Int" => return MadeKind(state: s, value: KInt)
    "Float" => return MadeKind(state: s, value: KFloat)
    "Bool" => return MadeKind(state: s, value: KBool)
    "String" => return MadeKind(state: s, value: KText)
    "Bytes" => return MadeKind(state: s, value: KBytes)
    "List" =>
      if len(args) == 0
        return MadeKind(state: s, value: KList(item: KDyn))
      m = kind_in(c, s, at(args, 0), depth + 1)
      item = m.value
      g = m.state
      k = list_kind(g.kinds, item)
      return MadeKind(state: g, value: k)
    _ => return kind_declared(c, s, name, depth)

fn kind_declared(c: Ctx, s: Low, name: String, depth: Int) -> MadeKind
  match names.find_type(c.env, name)
    names.TypeEntry t =>
      match t.decl.body
        RecordBody => return MadeKind(state: s, value: KRec(name: name))
        Rhs r =>
          if len(r.alts) == 1 && names.is_refine(c.env, at(r.alts, 0))
            return kind_in(c, s, at(r.alts, 0), depth + 1)
          return union_named(c, s, name, r.alts, depth)
    NoKey =>
      match names.find_variant(c.env, name)
        names.VariantEntry v =>
          if v.fields is NoFields
            return MadeKind(state: s, value: KOne(name: name))
          return MadeKind(state: s, value: KRec(name: name))
        NoKey =>
          match names.builtin_union(name)
            NoKey => return MadeKind(state: s, value: KDyn)
            arms => return union_kind(s, arms.map(v => KOne(name: v)))

// lower.rs:576
fn union_named(c: Ctx, s: Low, name: String, shapes: List<TypeExpr>, depth: Int) -> MadeKind
  match get(s.kinds.by_name, name)
    NoKey => _ = name
    k => return MadeKind(state: s, value: k)
  id = s.kinds.count
  m = kinds_in(c, (s with kinds: add_named(s.kinds, name, id)), shapes, depth + 1)
  all = m.value
  f = flat_arms(m.state, all)
  arms = f.value
  var k = KDyn as Kind
  if len(arms) == 1
    k = at(arms, 0)
  else if is_boxed(arms)
    k = KUnion(id: id)
  g = f.state
  return MadeKind(state: (g with kinds: end_named(g.kinds, name, id, arms, k)), value: k)

fn add_named(u: Kinds, name: String, id: Int) -> Kinds
  return u with count: id + 1, with_name: put(u.with_name, id, true), by_name: put(u.by_name, name, KUnion(id: id))

fn end_named(u: Kinds, name: String, id: Int, arms: List<Kind>, k: Kind) -> Kinds
  return set_arms((u with by_name: put(u.by_name, name, k)), id, arms)

// lower.rs:597
fn trusted(c: Ctx, s: Low, t: PlacedType, k: Kind) -> MadeBool
  return trusted_in(c, s, t, k, 0, [])

// asked: typy, o które już pytamy wyżej. To samo pytanie w środku nie wnosi nic nowego.
// lower.rs:600
fn trusted_in(c: Ctx, s: Low, t: PlacedType, k: Kind, depth: Int, asked: List<String>) -> MadeBool
  if k is KNever
    return MadeBool(state: s, value: true)
  if depth > 20
    return MadeBool(state: s, value: false)
  if is_union(k)
    key = t.place + "|" + kind_key(k)
    if contains(asked, key)
      return MadeBool(state: s, value: true)
    arms = arms_of(s.kinds, k)
    var g = s
    for a in arms
      if a is KDyn
        return MadeBool(state: g, value: false)
      m = trusted_in(c, g, t, a, depth + 1, asked + [key])
      if not m.value
        return m
      g = m.state
    return MadeBool(state: g, value: len(arms) > 0)
  parts = alts(t)
  if len(parts) != 1
    return trusted_any(c, s, parts, k, depth, asked)
  match at(parts, 0).shape
    NamedType n =>
      if n.cond is not NoCond
        return MadeBool(state: s, value: false)
      return trusted_name(c, s, at(parts, 0), n.name, k, depth, asked)
    UnionType => return MadeBool(state: s, value: false)

fn trusted_name(c: Ctx, s: Low, t: PlacedType, name: String, k: Kind, depth: Int, asked: List<String>) -> MadeBool
  match name, k
    "Int", KInt => return MadeBool(state: s, value: true)
    "Float", KFloat => return MadeBool(state: s, value: true)
    "Bool", KBool => return MadeBool(state: s, value: true)
    "String", KText => return MadeBool(state: s, value: true)
    "Bytes", KBytes => return MadeBool(state: s, value: true)
    "List", KList l =>
      args = type_args(t)
      if len(args) == 0
        return MadeBool(state: s, value: true)
      return trusted_in(c, s, at(args, 0), l.item, depth + 1, asked)
    _, _ => _ = name
  match names.find_type(c.env, name)
    names.TypeEntry d =>
      match d.decl.body
        RecordBody =>
          m = kind_of(c, s, t.shape)
          same = m.value == k
          return MadeBool(state: m.state, value: same)
        Rhs r =>
          parts = type_alts(name, r.alts)
          if len(parts) == 1 && names.is_refine(c.env, at(r.alts, 0))
            return trusted_in(c, s, at(parts, 0), k, depth + 1, asked)
          return trusted_any(c, s, parts, k, depth, asked)
    NoKey =>
      if not is_rec(k) && not is_one(k)
        return MadeBool(state: s, value: false)
      if label_of(k) == name
        return MadeBool(state: s, value: true)
      m = kind_of(c, s, t.shape)
      u = m.value
      g = m.state
      ok = is_union(u) && has_arm(g.kinds, u, k)
      return MadeBool(state: g, value: ok)

fn label_of(k: Kind) -> String
  match k
    KRec r => return r.name
    KOne o => return o.name
    _ => return ""

fn type_alts(name: String, shapes: List<TypeExpr>) -> List<PlacedType>
  return alts(placed(UnionType(alts: shapes), "t" + name))

// Unia: jeden z członów przyjmuje wartość bez zmian, a żaden inny nie mógłby jej przejąć (Money bierze Int).
// lower.rs:639
fn trusted_any(c: Ctx, s: Low, parts: List<PlacedType>, k: Kind, depth: Int, asked: List<String>) -> MadeBool
  var g = s
  if is_rec(k) || is_one(k)
    for a in parts
      m = trusted_in(c, g, a, k, depth + 1, asked)
      if m.value
        return m
      g = m.state
    return MadeBool(state: g, value: false)
  var takers = []
  for a in parts
    m = kind_of(c, g, a.shape)
    t = m.value
    g = m.state
    if takes(g.kinds, t, k)
      takers = takers + [a]
  if len(takers) != 1
    return MadeBool(state: g, value: false)
  return trusted_in(c, g, at(takers, 0), k, depth + 1, asked)

fn takes(u: Kinds, a: Kind, k: Kind) -> Bool
  match a
    KDyn => return true
    KFloat => return k is KInt || k is KFloat
    KUnion => return len(arms_of(u, a).filter(x => takes(u, x, k))) > 0
    KNever => return k is KNever
    KInt => return k is KInt
    KBool => return k is KBool
    KText => return k is KText
    KBytes => return k is KBytes
    KLines => return k is KLines
    KList => return k is KList
    KRec => return k is KRec
    KOne => return k is KOne

fn is_record(c: Ctx, name: String) -> Bool
  match names.find_type(c.env, name)
    names.TypeEntry t => return t.decl.body is RecordBody
    NoKey => return false
