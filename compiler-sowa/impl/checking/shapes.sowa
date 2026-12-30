fn terms_of(env: names.Env, name: String) -> List<TypeExpr>
  match names.find_type(env, name)
    names.TypeEntry t =>
      match t.decl.body
        Rhs r => return r.alts
        RecordBody => return []
    NoKey => return []

fn fields_of(env: names.Env, name: String) -> MaybeFields
  match names.find_type(env, name)
    names.TypeEntry t =>
      match t.decl.body
        RecordBody r => return Fields(list: r.fields)
        Rhs => return NoFields
    NoKey => return NoFields

fn is_record(env: names.Env, name: String) -> Bool
  match names.find_type(env, name)
    names.TypeEntry t => return t.decl.body is RecordBody
    NoKey => return false

fn flat(env: names.Env, shape: TypeExpr) -> List<TypeExpr>
  return add_flat(env, shape, [], 0)

fn add_flat(env: names.Env, shape: TypeExpr, found: List<TypeExpr>, depth: Int) -> List<TypeExpr>
  match shape
    UnionType u => return add_all_flat(env, u.alts, found, depth)
    NamedType t =>
      if depth < 20
        terms = terms_of(env, t.name)
        if len(terms) > 0
          return add_all_flat(env, terms, found, depth + 1)
      match names.builtin_union(t.name)
        List variants => return found + variants.map(v => names.named(v))
        NoKey => return found + [shape]

fn add_all_flat(env: names.Env, shapes: List<TypeExpr>, found: List<TypeExpr>, depth: Int) -> List<TypeExpr>
  var out = found
  for x in shapes
    out = add_flat(env, x, out, depth)
  return out

fn has_name(shapes: List<TypeExpr>, name: String) -> Bool
  for x in shapes
    if name_of(x) == name
      return true
  return false

// Unia nie ma nazwy.
fn name_of(shape: TypeExpr) -> String
  match shape
    NamedType t => return t.name
    UnionType => return ""

fn base(env: names.Env, shape: TypeExpr) -> String
  return base_in(env, shape, 0)

fn base_in(env: names.Env, shape: TypeExpr, depth: Int) -> String
  name = name_of(shape)
  if names.is_prim(name) || name == "List" || name == "Map" || is_record(env, name)
    return name
  terms = terms_of(env, name)
  if len(terms) == 1 && depth < 20
    return base_in(env, at(terms, 0), depth + 1)
  return ""

fn cap_of(shape: TypeExpr) -> String
  name = name_of(shape)
  if names.is_cap(name)
    return name
  return ""

fn cap_in(shape: MaybeType) -> String
  known = shape as TypeExpr or return ""
  return cap_of(known)

// Argumenty typu List albo Map, także za aliasem.
fn generic(env: names.Env, shape: TypeExpr, want: String, depth: Int) -> List<TypeExpr>
  match shape
    UnionType => return []
    NamedType t =>
      if t.name == want
        return t.args
      terms = terms_of(env, t.name)
      if len(terms) == 1 && depth < 19
        return generic(env, at(terms, 0), want, depth + 1)
      return []

fn elem(env: names.Env, shape: TypeExpr) -> MaybeType
  args = generic(env, shape, "List", 0)
  if len(args) == 0
    return NoType
  return at(args, 0)

fn elem_in(env: names.Env, shape: MaybeType) -> MaybeType
  known = shape as TypeExpr or return NoType
  return elem(env, known)

fn entry(env: names.Env, shape: TypeExpr) -> MaybeEntry
  args = generic(env, shape, "Map", 0)
  if len(args) < 2
    return NoEntry
  return Entry(key: at(args, 0), value: at(args, 1))

fn entry_in(env: names.Env, shape: MaybeType) -> MaybeEntry
  known = shape as TypeExpr or return NoEntry
  return entry(env, known)

fn field_type(env: names.Env, shape: TypeExpr, name: String) -> MaybeType
  match fields_of(env, base(env, shape))
    Fields f => return find_field(f.list, name)
    NoFields => _ = shape
  found = names.find_variant(env, name_of(shape)) as names.VariantEntry or return NoType
  match found.fields
    Fields f => return find_field(f.list, name)
    NoFields => return NoType

fn find_field(fields: List<Field>, name: String) -> MaybeType
  for x in fields
    if x.name == name
      return x.shape
  return NoType

type Nums
  desc Liczby w typie: droga do nich przez listy (L) i słowniki (M), czy bywa Int i czy Float albo Money.

  path: String
  int: Bool
  real: Bool

fn nums(env: names.Env, shape: TypeExpr) -> Nums
  var inner = shape
  var path = ""
  var deeper = true
  while deeper && len(path) < 20
    match elem(env, inner), entry(env, inner)
      TypeExpr x, _ =>
        path = path + "L"
        inner = x
      _, Entry e =>
        path = path + "M"
        inner = e.value
      _, _ => deeper = false
  kinds = flat(env, inner).map(x => base(env, x))
  return Nums(path: path, int: contains(kinds, "Int"), real: contains(kinds, "Float") || contains(kinds, "Money"))

fn blend(env: names.Env, real: TypeExpr, int: TypeExpr) -> Bool
  a = nums(env, real)
  if a.int || not a.real
    return false
  b = nums(env, int)
  return a.path == b.path && b.int && not b.real

fn takes_both(env: names.Env, shape: TypeExpr) -> Bool
  found = nums(env, shape)
  return found.int && found.real

fn convert(env: names.Env, real: TypeExpr, int: String) -> String
  if has_money(env, real)
    return "to_money(" + int + ", 2)"
  return "to_float(" + int + ")"

fn has_money(env: names.Env, shape: TypeExpr) -> Bool
  match elem(env, shape), entry(env, shape)
    TypeExpr x, _ => return has_money(env, x)
    _, Entry e => return has_money(env, e.value)
    _, _ => return len(flat(env, shape).filter(x => base(env, x) == "Money")) > 0

fn is_open(env: names.Env, shape: TypeExpr) -> Bool
  for x in flat(env, shape)
    match x
      UnionType => return true
      NamedType t =>
        if has_key(env.variants, t.name) || is_record(env, t.name) || len(t.args.filter(a => is_open(env, a))) > 0
          return true
  return false

fn is_vague(env: names.Env, shape: TypeExpr) -> Bool
  match base(env, shape)
    "List" =>
      item = elem(env, shape) as TypeExpr or return true
      return is_vague(env, item)
    "Map" =>
      found = entry(env, shape) as Entry or return true
      return is_vague(env, found.value)
    _ => return false

fn is_guessed(shape: TypeExpr) -> Bool
  match shape
    NamedType t => return t.line == 0
    UnionType => return false

fn clash(env: names.Env, want: TypeExpr, have: TypeExpr) -> Clash
  wants = flat(env, want)
  var out = Fits
  for h in flat(env, have)
    have_name = clash_name(env, h)
    if have_name == ""
      return Fits
    for w in wants
      want_name = clash_name(env, w)
      // Gdy pasuje choć jedna możliwość, resztą zajmują się unhandled, try i match.
      match inner_clash(env, w, want_name, h, have_name)
        Fits => return Fits
        Differs d =>
          if out == Fits
            out = d
  return out

fn clash_name(env: names.Env, shape: TypeExpr) -> String
  name = name_of(shape)
  if has_key(env.variants, name)
    return name
  return base(env, shape)

fn inner_clash(env: names.Env, want: TypeExpr, want_name: String, have: TypeExpr, have_name: String) -> Clash
  if want_name == ""
    return Fits
  if not fits(want_name, have_name)
    return Differs(want: want_name, have: have_name)
  if want_name == "List"
    match elem(env, want), elem(env, have)
      TypeExpr w, TypeExpr h => return clash(env, w, h)
      _, _ => return Fits
  if want_name == "Map"
    match entry(env, want), entry(env, have)
      Entry w, Entry h =>
        key = clash(env, w.key, h.key)
        if key != Fits
          return key
        return clash(env, w.value, h.value)
      _, _ => return Fits
  return Fits

fn shown(env: names.Env, shape: TypeExpr) -> String
  kind = base(env, shape)
  if kind == "" || kind == "List" || kind == "Map"
    return names.type_text(shape)
  return kind

fn bad_key(env: names.Env, key: TypeExpr) -> String
  for x in flat(env, key)
    name = name_of(x)
    known = names.is_type(env, name) || names.variant_fields(env, name) is not NoKey
    if known && not contains(names.key_types(), name)
      return name
  return ""

fn fits(want: String, have: String) -> Bool
  return want == have || (have == "Int" && (want == "Money" || want == "Float"))

fn is_num(kind: String) -> Bool
  return kind == "Int" || kind == "Money" || kind == "Float"

fn mixed(a: String, b: String) -> String
  if (a == "Money" && b == "Float") || (a == "Float" && b == "Money")
    return "; kwotę z Float robi to_money(x, miejsca), Float z kwoty to_float(x), a stałą kwotę zapisuje się `0.5 as Money`"
  return ""

fn list_of(item: MaybeType) -> TypeExpr
  match item
    TypeExpr x => return NamedType(name: "List", args: [x], cond: NoCond, fields: NoFields, line: 0)
    NoType => return names.named("List")

fn map_of(key: TypeExpr, value: TypeExpr) -> TypeExpr
  return NamedType(name: "Map", args: [key, value], cond: NoCond, fields: NoFields, line: 0)

fn own_name(name: String) -> String
  parts = split(name, ".")
  return at(parts, len(parts) - 1)

fn dir_hint(env: names.Env, name: String) -> String
  return names.hint(name, keys(env.types) + keys(env.variants))

fn without_last(shapes: List<TypeExpr>) -> List<TypeExpr>
  var out = []
  for x in shapes
    if len(out) + 1 < len(shapes)
      out = out + [x]
  return out
