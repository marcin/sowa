// Env w budowie. specs i imps to numery w sources: funkcja ma w src/ i w impl/ po jednym miejscu.
type Draft
  types: Map<String, Int>
  type_list: List<TypeEntry>
  variants: Map<String, Int>
  variant_list: List<VariantEntry>
  specs: Map<String, Int>
  imps: Map<String, Int>
  sources: List<FnSource>
  diags: List<Diag>

fn build(files: List<SourceFile>) -> Env
  var draft = empty_draft()
  // Najpierw nazwy typów, bo od nich zależy, czy człon unii to nowy wariant.
  for f in files
    for item in f.items
      match item
        TypeDecl t => draft = add_type(draft, f, t)
        FnDecl => _ = item
  for f in files
    for item in f.items
      match item
        TypeDecl t => draft = add_terms(draft, f, t)
        FnDecl d => draft = add_fn(draft, f, d)
  return finished(draft)

fn empty_draft() -> Draft
  unions = [
    "Get", "Post", "Put", "Patch", "Delete", "MailRejected", "MailTimeout", "NoFile", "FileRefused"
  ]
  // Warianty bez typu-unii: zwracają je operacje wbudowane.
  loose = [
    "HttpError", "DbError", "NoRow", "NotANumber", "NotADate", "Sent", "NoKey", "NotText", "FileSaved", "NoValue", "NoField"
  ]
  var draft = Draft(
    types: empty_map(), type_list: [], variants: empty_map(), variant_list: [], specs: empty_map(), imps: empty_map(), sources: [], diags: []
  )
  for name in unions + loose
    draft = add_variant(draft, name, VariantEntry(fields: NoFields, file: "(wbudowane)", line: 0))
  return draft

fn add_type(draft: Draft, file: SourceFile, decl: TypeDecl) -> Draft
  if is_builtin_type(decl.name)
    return add_diag(draft, Diag(file: file.path, line: decl.line, message: "typ " + decl.name + " jest wbudowany"))
  match get(draft.types, decl.name)
    Int i =>
      message = "typ " + decl.name + " jest już zdefiniowany w " + at(draft.type_list, i).file.path
      return add_diag(draft, Diag(file: file.path, line: decl.line, message: message))
    NoKey =>
      place = len(draft.type_list)
      return draft with types: put(draft.types, decl.name, place), type_list: draft.type_list + [TypeEntry(decl: decl, file: file)]

fn add_variant(draft: Draft, name: String, entry: VariantEntry) -> Draft
  place = len(draft.variant_list)
  return draft with variants: put(draft.variants, name, place), variant_list: draft.variant_list + [entry]

fn add_terms(draft: Draft, file: SourceFile, decl: TypeDecl) -> Draft
  var out = draft
  match decl.body
    Rhs r =>
      for term in r.alts
        match term
          NamedType t => out = add_term(out, file, t, len(r.alts))
          UnionType => out = out
    RecordBody => out = out
  return out

fn add_term(draft: Draft, file: SourceFile, term: NamedType, terms: Int) -> Draft
  if is_builtin_type(term.name) || has_key(draft.types, term.name)
    return draft
  if len(term.args) > 0 || term.cond is not NoCond
    return add_diag(draft, Diag(file: file.path, line: term.line, message: "nieznany typ " + term.name))
  match get(draft.variants, term.name)
    Int i =>
      old = at(draft.variant_list, i)
      // Wbudowany błąd może być członem własnej unii: type Blad = NotText | FileError.
      if old.line == 0 && term.fields is NoFields && terms > 1
        return draft
      place = old.file + ":" + to_string(old.line)
      message = "wariant " + term.name + " jest już zdefiniowany (" + place + "); nazwy wariantów są unikalne w katalogu"
      return add_diag(draft, Diag(file: file.path, line: term.line, message: message))
    NoKey => return add_variant(draft, term.name, VariantEntry(fields: term.fields, file: file.path, line: term.line))

fn add_diag(draft: Draft, diag: Diag) -> Draft
  return draft with diags: draft.diags + [diag]

fn add_fn(draft: Draft, file: SourceFile, decl: FnDecl) -> Draft
  var places = draft.specs
  if file.is_impl
    places = draft.imps
  match get(places, decl.name)
    Int i =>
      message = "funkcja " + decl.name + " jest już zdefiniowana w " + at(draft.sources, i).file.path
      return add_diag(draft, Diag(file: file.path, line: decl.line, message: message + "; nazwy funkcji są unikalne w katalogu"))
    NoKey => _ = places
  place = len(draft.sources)
  added = draft with sources: draft.sources + [FnSource(decl: decl, file: file)]
  if file.is_impl
    return added with imps: put(added.imps, decl.name, place)
  return added with specs: put(added.specs, decl.name, place)

fn finished(draft: Draft) -> Env
  var types = empty_map()
  var type_list = []
  for name in sorted_names(keys(draft.types))
    types = put(types, name, len(type_list))
    type_list = type_list + [at(draft.type_list, place_of(draft.types, name))]
  var variants = empty_map()
  var variant_list = []
  for name in sorted_names(keys(draft.variants))
    variants = put(variants, name, len(variant_list))
    variant_list = variant_list + [at(draft.variant_list, place_of(draft.variants, name))]
  var fns = empty_map()
  var fn_list = []
  only_imps = keys(draft.imps).filter(x => not has_key(draft.specs, x))
  for name in sorted_names(keys(draft.specs) + only_imps)
    fns = put(fns, name, len(fn_list))
    first = at(draft.sources, get(draft.specs, name) as Int or place_of(draft.imps, name))
    fn_list = fn_list + [entry(first, source_of(draft, draft.specs, name), source_of(draft, draft.imps, name))]
  return Env(
    types: types, variants: variants, fns: fns, type_list: type_list, variant_list: variant_list, fn_list: fn_list, diags: draft.diags
  )

// Osobna funkcja, bo klucze ze słownika mają w `build --native` nieznany typ, a wywołanie z takim
// argumentem kopiuje wszystkie pozostałe, np. cały Draft.
fn sorted_names(all: List<String>) -> List<String>
  return sort_by(all, x => x)

fn place_of(places: Map<String, Int>, name: String) -> Int
  return get(places, name) as Int or 0

fn source_of(draft: Draft, places: Map<String, Int>, name: String) -> MaybeFn
  match get(places, name)
    Int i => return at(draft.sources, i)
    NoKey => return NoFn

// `first` to miejsce w src/, a gdy go nie ma, w impl/.
fn entry(first: FnSource, spec: MaybeFn, imp: MaybeFn) -> FnEntry
  match imp
    FnSource i => return FnEntry(decl: first.decl, file: first.file, body: i.decl.body, spec: spec, imp: imp)
    NoFn => return FnEntry(decl: first.decl, file: first.file, body: NoBody, spec: spec, imp: imp)

// Nie `at(lista, try get(…))`: `build --native` nie zna typu po `try` i kopiowałby całą listę.
fn find_fn(env: Env, name: String) -> FnEntry | NoKey
  match get(env.fns, name)
    Int i => return at(env.fn_list, i)
    NoKey => return NoKey

fn find_type(env: Env, name: String) -> TypeEntry | NoKey
  match get(env.types, name)
    Int i => return at(env.type_list, i)
    NoKey => return NoKey

fn find_variant(env: Env, name: String) -> VariantEntry | NoKey
  match get(env.variants, name)
    Int i => return at(env.variant_list, i)
    NoKey => return NoKey

fn is_type(env: Env, name: String) -> Bool
  return is_builtin_type(name) || has_key(env.types, name)

fn record_fields(env: Env, name: String) -> List<String> | NoKey
  match builtin_record(name)
    List fields => return fields.map(f => f.name)
    NoKey =>
      entry = try find_type(env, name)
      match entry.decl.body
        RecordBody r => return r.fields.map(f => f.name)
        Rhs => return NoKey

fn variant_fields(env: Env, name: String) -> List<String> | NoKey
  entry = try find_variant(env, name)
  match entry.fields
    Fields f => return f.list.map(x => x.name)
    NoFields => return NoKey

fn try_rest(env: Env, call: Expr) -> List<TypeExpr>
  match call.kind
    Call c =>
      match find_fn(env, c.name)
        FnEntry f =>
          match f.decl.result
            TypeExpr t => return tail(alts(t))
            NoType => return []
        NoKey =>
          match builtin_try(c.name)
            BuiltinTry b => return [named(b.error)]
            NoKey => return []
    MethodCall m => return method_errors(m.name).map(e => named(e))
    _ => return []

fn tail(xs: List<TypeExpr>) -> List<TypeExpr>
  var out = []
  var first = true
  for x in xs
    if not first
      out = out + [x]
    first = false
  return out

fn method_errors(name: String) -> List<String>
  return cap_try("Mailer", name) + cap_try("Files", name)

fn leaves(env: Env, shape: TypeExpr) -> List<String>
  return add_leaves(env, shape, [], 0)

fn add_leaves(env: Env, shape: TypeExpr, found: List<String>, depth: Int) -> List<String>
  if depth > 20
    return found
  var out = found
  for a in alts(shape)
    match a
      NamedType t => out = add_named(env, t.name, out, depth)
      UnionType => out = out
  return out

fn add_named(env: Env, name: String, found: List<String>, depth: Int) -> List<String>
  match builtin_union(name)
    List leafs => return found + leafs
    NoKey => _ = name
  match terms_of(env, name)
    Terms t =>
      terms = t.list
      if len(terms) == 1 && is_single_refine(env, at(terms, 0))
        return found + [name]
      var out = found
      for term in terms
        out = add_leaves(env, term, out, depth + 1)
      return out
    NoTerms => return found + [name]

// Człony typu zapisanego po `=`. NoTerms: to rekord, wariant albo nazwa wbudowana. Wariant, a nie
// `List<TypeExpr> | NoKey`, bo gałąź `List x` kopiuje w `build --native` całą listę.
type MaybeTerms = Terms(list: List<TypeExpr>) | NoTerms

fn terms_of(env: Env, name: String) -> MaybeTerms
  match find_type(env, name)
    TypeEntry e =>
      match e.decl.body
        Rhs r => return Terms(list: r.alts)
        RecordBody => return NoTerms
    NoKey => return NoTerms

fn is_refine(env: Env, shape: TypeExpr) -> Bool
  match shape
    NamedType t => return is_type(env, t.name) && t.fields is NoFields && (t.cond is Cond || leaves(env, shape) == [t.name])
    UnionType => return false

fn flatten(env: Env, shape: TypeExpr) -> Flat
  return flatten_in(env, shape, 0)

fn flatten_in(env: Env, shape: TypeExpr, depth: Int) -> Flat
  match shape
    UnionType => return Flat(base: type_text(shape), conds: [])
    NamedType t =>
      own = own_conds(t.cond)
      match terms_of(env, t.name)
        Terms r =>
          if len(r.list) == 1 && depth < 20 && is_refine(env, at(r.list, 0))
            inner = flatten_in(env, at(r.list, 0), depth + 1)
            return Flat(base: inner.base, conds: inner.conds + own)
        NoTerms => _ = own
      if len(t.args) == 0
        return Flat(base: t.name, conds: own)
      return Flat(base: t.name + "<" + join(t.args.map(a => type_text(a)), ", ") + ">", conds: own)

fn own_conds(cond: MaybeCond) -> List<Expr>
  match cond
    Cond c => return [to_alpha(c.test, c.param)]
    NoCond => return []

// `type Quantity = Int(α > 0)` to zawężenie, a nie unia: jego liść to sama nazwa.
// `type SendError = MailError` bez warunku to inna nazwa tej samej unii, więc się rozwija.
fn is_single_refine(env: Env, term: TypeExpr) -> Bool
  match term
    NamedType t => return is_type(env, t.name) && (t.cond is Cond || not is_union(env, t.name, 0))
    UnionType => return false

fn is_union(env: Env, name: String, depth: Int) -> Bool
  if builtin_union(name) is not NoKey
    return true
  match terms_of(env, name)
    Terms t => return len(t.list) > 1 || (depth < 20 && is_other_name(env, at(t.list, 0), depth))
    NoTerms => return false

fn is_other_name(env: Env, term: TypeExpr, depth: Int) -> Bool
  match term
    NamedType t => return t.cond is NoCond && is_union(env, t.name, depth + 1)
    UnionType => return false

fn dir_of(file: SourceFile) -> String
  parts = split(file.module, "/")
  if len(parts) == 1
    return ""
  return at(parts, 0)

fn full(file: SourceFile, name: String) -> String
  dir = dir_of(file)
  if dir == ""
    return name
  return dir + "." + name

fn hint(name: String, known: List<String>) -> String
  found = known.filter(k => contains(k, ".") && drop_prefix(k, at(split(k, "."), 0) + ".") == name)
  if len(found) == 0
    return ""
  return "; jest " + join(distinct(sort_by(found, k => k)), " i ")
