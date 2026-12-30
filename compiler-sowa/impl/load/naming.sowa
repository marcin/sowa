fn no_names() -> Names
  return Names(fns: empty_map(), types: empty_map(), variants: empty_map(), own: "", dir: NoName)

fn names_of(files: List<SourceFile>, public: Public, own: String) -> Names
  env = names.build(files)
  var fns = empty_map()
  for f in env.fn_list
    fns = put(fns, f.decl.name, place_public(f.spec, public) || place_public(f.imp, public))
  var types = empty_map()
  var variants = empty_map()
  for t in env.type_list
    shown = file_public(t.file, public)
    types = put(types, t.decl.name, shown)
    match t.decl.body
      Rhs r =>
        for name in r.alts.map(a => term_name(a))
          // Linia 0 to wariant wbudowany: w unii biblioteki zostaje sobą.
          match names.find_variant(env, name)
            names.VariantEntry v =>
              if v.line != 0
                variants = put(variants, name, OwnVariant(public: shown, owner: t.decl.name))
            NoKey => _ = name
      RecordBody => _ = shown
  return Names(fns: fns, types: types, variants: variants, own: own, dir: NoName)

fn term_name(term: TypeExpr) -> String
  match term
    NamedType t => return t.name
    UnionType => return ""

fn place_public(place: names.MaybeFn, public: Public) -> Bool
  match place
    names.FnSource f => return file_public(f.file, public)
    names.NoFn => return false

fn file_public(file: SourceFile, public: Public) -> Bool
  match public
    AnyFile => return true
    SpecFile => return not file.is_impl
    ModuleFile m => return not file.is_impl && file.module == m.module

fn nothing_known() -> Known
  return Known(places: empty_map(), list: [])

fn add_names(known: Known, place: String, own: Names) -> Known
  return Known(places: put(known.places, place, len(known.list)), list: known.list + [own])

fn find_names(known: Known, place: String) -> Names | NoKey
  match get(known.places, place)
    Int i => return at(known.list, i)
    NoKey => return NoKey

fn is_public(own: Names, name: String) -> Bool
  return get(own.fns, name) == true || type_public(own, name) == true

fn good_name(name: String) -> Bool
  return matches(name, "^[a-z][a-z0-9_]*$") && not syntax.is_keyword(name)

fn misused(known: Known, path: String, nodes: List<Node>) -> List<Diag>
  var out = []
  for n in nodes
    match n
      TypeNode t => out = out + problem(known, path, t.name, t.line, AsTypeName)
      PatternNode p => out = out + problem(known, path, p.name, p.line, AsTypeName)
      ExprNode e =>
        match e.expr.kind
          MethodCall m => out = out + problem(known, path, qualified_name(known, m.object, m.name), e.expr.line, AsCall(typed: len(m.types) > 0))
          FieldOf f => out = out + problem(known, path, qualified_name(known, f.object, f.name), e.expr.line, AsValue)
          _ => out = out
  return out

// Jak kod używa nazwy.
type Use = AsTypeName | AsValue | AsCall(typed: Bool)

fn problem(known: Known, path: String, name: String, line: Int, use: Use) -> List<Diag>
  if not contains(name, ".")
    return []
  message = refusal(known, name, use)
  if message == ""
    return []
  return [Diag(file: path, line: line, message: message)]

// `orders` i `total` z `orders.total` jako jedna nazwa; pusta, gdy przed kropką nie stoi nic z `known`.
fn qualified_name(known: Known, object: Expr, name: String) -> String
  match object.kind
    Ident i =>
      if has_key(known.places, i.name)
        return i.name + "." + name
      return ""
    FieldOf f =>
      // Sam obiekt też może być już nazwą, np. wariantem `orders.Open`.
      inner = qualified_name(known, f.object, f.name)
      if inner == "" || refusal(known, inner, AsValue) != ""
        return ""
      return inner + "." + name
    _ => return ""

// Dlaczego nie wolno tak użyć nazwy; pusty tekst, gdy wolno.
fn refusal(known: Known, name: String, use: Use) -> String
  place = at(split(name, "."), 0)
  own = drop_prefix(name, place + ".")
  match find_names(known, place)
    NoKey => return ""
    Names there =>
      message = denied(there, place, own)
      if message != ""
        return message
      is_fn = type_public(there, own) is NoKey
      match use
        AsCall c =>
          if c.typed
            return name + " nie bierze typu w < >"
        AsValue =>
          if is_fn && there.dir is NoName
            return name + " to funkcja z biblioteki: wywołaj ją z argumentami w nawiasach"
          if is_fn
            return name + " to funkcja: wywołaj ją z argumentami w nawiasach"
        AsTypeName =>
          if is_fn
            return name + " to funkcja, a nie typ"
      return ""

fn denied(there: Names, place: String, name: String) -> String
  shown = type_public(there, name)
  if shown is Bool || (not has_key(there.fns, name) && is_upper_start(name))
    return denied_as(there, place, name, shown, there.types, "typu", " jest wewnętrzny w bibliotece ", "typy")
  return denied_as(there, place, name, get(there.fns, name), there.fns, "funkcji", " jest wewnętrzna w bibliotece ", "funkcje")

fn denied_as(there: Names, place: String, name: String, shown: Bool | NoKey, all: Map<String, Bool>, what: String, internal: String, only: String) -> String
  match shown
    Bool b =>
      if b
        return ""
      return name + internal + place + "; publiczne są tylko " + only + " z jej src/" + there.own + ".sowa"
    NoKey =>
      has = join(keys(all).filter(k => get(all, k) == true), ", ")
      match there.dir
        Named d =>
          return "w " + d.name + " nie ma " + what + " " + name + " (" + some(has, "są: ", "nie ma tam żadnych") + "); zmienna nie może nazywać się jak katalog"
        NoName => return "biblioteka " + place + " nie ma " + what + " " + name + " (" + some(has, "ma: ", "nie ma żadnych publicznych") + ")"

fn some(found: String, start: String, otherwise: String) -> String
  if found == ""
    return otherwise
  return start + found

fn is_upper_start(name: String) -> Bool
  if name == ""
    return false
  first = at(chars(name), 0)
  return lower(first) != first

fn foreign_variants(known: Known, file: SourceFile) -> List<Diag>
  var out = []
  for item in file.items
    match item
      TypeDecl t =>
        match t.body
          Rhs r =>
            for a in r.alts
              out = out + foreign_variant(known, file.path, a)
          RecordBody => out = out
      FnDecl => out = out
  return out

fn foreign_variant(known: Known, path: String, term: TypeExpr) -> List<Diag>
  match term
    UnionType => return []
    NamedType t =>
      if not contains(t.name, ".")
        return []
      place = at(split(t.name, "."), 0)
      there = find_names(known, place) as Names or return []
      variant = get(there.variants, drop_prefix(t.name, place + ".")) as OwnVariant or return []
      if not variant.public
        return []
      message = t.name + " to wariant z innego miejsca; do własnego typu wpisz cały typ " + place + "." + variant.owner
      return [Diag(file: path, line: t.line, message: message)]
