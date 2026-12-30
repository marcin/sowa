fn check_signatures(s: State, project: load.Project) -> State
  var out = s
  // Funkcje bibliotek sprawdza library.errors, razem z całym ich projektem.
  for f in s.env.fn_list
    if not f.file.is_lib
      out = check_sources(out, project, f.decl.name, f)
  // Funkcje prywatne (tylko w impl) wołane z innego modułu.
  for file in project.files
    for item in file.items
      match item
        FnDecl d =>
          match d.body
            Body b => out = check_private_calls(out, project, file, b.steps)
            NoBody => out = out
        TypeDecl => out = out
  return out

fn check_sources(s: State, project: load.Project, name: String, f: names.FnEntry) -> State
  match f.spec, f.imp
    names.FnSource spec, names.FnSource imp => return check_pair(s, project, name, spec, imp)
    names.FnSource spec, _ =>
      place = project.impl_dir + "/" + spec.file.module + ".sw"
      return err_in(s, spec.file.path, spec.decl.line, name + " nie ma ciała w " + place)
    _, names.FnSource imp =>
      if imp.decl.body == NoBody
        return err_in(s, imp.file.path, imp.decl.line, name + " nie ma ciała")
      return s
    _, _ => return s

fn check_pair(s: State, project: load.Project, name: String, spec: names.FnSource, imp: names.FnSource) -> State
  var out = s
  line = imp.decl.line
  want = names.signature(spec.decl)
  have = names.signature(imp.decl)
  if want != have
    place = spec.file.path + ":" + to_string(spec.decl.line)
    text = "sygnatura różni się od specyfikacji (" + place + "):\n  src:  " + want + "\n  impl: " + have
    out = err_in(out, imp.file.path, line, text)
  if spec.file.module != imp.file.module
    place = project.impl_dir + "/" + spec.file.module + ".sw"
    text = name + " jest w specyfikacji " + spec.file.path + ", więc jego ciało należy do " + place
    out = err_in(out, imp.file.path, line, text)
  if spec.decl.body is Body
    out = err_in(out, spec.file.path, spec.decl.line, "specyfikacja w src/ nie ma ciała funkcji")
  if len(imp.decl.examples) + len(imp.decl.properties) == 0
    return out
  // Przykłady w impl są dozwolone dla funkcji prywatnych; tu to podwójne miejsce.
  return warn_in(out, imp.file.path, line, "przykłady funkcji ze specyfikacją należą do src/")

fn check_private_calls(s: State, project: load.Project, file: SourceFile, steps: List<Stmt>) -> State
  var out = s
  for c in calls_in(steps)
    match names.find_fn(out.env, c.name)
      names.FnEntry f =>
        if f.spec == names.NoFn && f.file.module != file.module
          home = f.file.module
          start = c.name + " jest prywatna w " + project.impl_dir + "/" + home + ".sw; żeby wołać ją z " + file.module
          out = err_in(out, file.path, c.line, start + ", dodaj ją do " + project.src_dir + "/" + home + ".sowa")
      NoKey => out = out
  return out

// ---------- typy ----------

fn check_fn_types(s: State, decl: FnDecl) -> State
  var out = s
  if decl.name == "run_main"
    out = err(out, decl.line, "run_main to w testach uruchomienie całego programu; nazwij tę funkcję inaczej")
  var seen = []
  for p in decl.params
    if contains(seen, p.name)
      out = err(out, p.line, "parametr " + p.name + " powtarza się")
    seen = seen + [p.name]
    out = check_caps_in(type_known(out, p.shape), p.shape, false)
  match decl.result
    TypeExpr r => return check_caps_in(type_known(out, r), r, true)
    NoType => return out

fn type_known(s: State, shape: TypeExpr) -> State
  var out = s
  for x in names.alts(shape)
    match x
      NamedType t => out = name_known(out, t)
      UnionType => out = out
  return out

fn name_known(s: State, t: NamedType) -> State
  var out = s
  if not names.is_type(s.env, t.name) && not has_key(s.env.variants, t.name)
    out = err(out, t.line, "nieznany typ " + t.name + dir_hint(s.env, t.name))
  if t.name == "List" && len(t.args) != 1
    out = err(out, t.line, "List bierze jeden typ: List<T>")
  if t.name == "Map"
    if len(t.args) == 2
      bad = bad_key(s.env, at(t.args, 0))
      if bad != ""
        kinds = join(names.key_types(), ", ")
        out = err(out, t.line, bad + " nie może być kluczem słownika; klucz to " + kinds + " albo wariant bez danych")
    else
      out = err(out, t.line, "Map bierze dwa typy, klucza i wartości: Map<K, V>")
  for x in t.args
    out = type_known(out, x)
  return out

// Uprawnienie nie może być wynikiem ani elementem listy albo słownika.
fn check_caps_in(s: State, shape: TypeExpr, in_result: Bool) -> State
  var out = s
  for x in names.alts(shape)
    match x
      NamedType t =>
        if in_result && names.is_cap(t.name)
          out = err(out, t.line, t.name + " to uprawnienie: nie może być wynikiem funkcji")
        for arg in t.args
          if cap_of(arg) != ""
            out = err(out, t.line, "uprawnienia nie mogą być elementami list ani słowników")
          out = check_caps_in(out, arg, in_result)
      UnionType => out = out
  return out

fn check_type_decl(s: State, decl: TypeDecl) -> State
  var out = s
  match decl.body
    RecordBody r =>
      var seen = []
      for x in r.fields
        if contains(seen, x.name)
          out = err(out, x.line, "pole " + x.name + " powtarza się")
        seen = seen + [x.name]
        out = check_field_type(out, x, "uprawnienie nie może być polem rekordu")
    Rhs r =>
      for x in r.alts
        match x
          NamedType t => out = check_variant(out, t)
          UnionType => out = out
  return out

fn check_variant(s: State, t: NamedType) -> State
  var out = s
  if names.is_type(s.env, t.name)
    out = type_known(out, t)
  match t.fields
    Fields f =>
      for x in f.list
        out = check_field_type(out, x, "uprawnienie nie może być polem wariantu")
    NoFields => out = out
  return out

fn check_field_type(s: State, x: Field, no_cap: String) -> State
  if cap_of(x.shape) == ""
    return check_json_names(type_known(s, x.shape), x.shape, x.line)
  return check_json_names(type_known(err(s, x.line, no_cap), x.shape), x.shape, x.line)

// W JSON-ie wariant z biblioteki stoi bez jej nazwy, więc w jednym polu nie mogą się spotkać `Empty`
// i `lib.Empty`: po odczytaniu nie byłoby wiadomo, który to.
fn check_json_names(s: State, shape: TypeExpr, line: Int) -> State
  var out = s
  // Unia może zawierać listę samej siebie, więc każdy typ raz.
  var done = empty_map()
  var todo = [shape]
  while len(todo) > 0
    last = at(todo, len(todo) - 1)
    todo = without_last(todo)
    text = names.type_text(last)
    if not has_key(done, text)
      done = put(done, text, true)
      var seen = empty_map()
      for x in flat(out.env, last)
        match x
          NamedType t =>
            todo = todo + t.args
            if has_key(out.env.variants, t.name)
              own = own_name(t.name)
              first = get(seen, own) as String or t.name
              seen = put(seen, own, first)
              if first != t.name
                message = " mają w JSON-ie tę samą nazwę, więc nie mogą być w jednym polu"
                out = err(out, line, first + " i " + t.name + message)
          UnionType => out = out
  return out
