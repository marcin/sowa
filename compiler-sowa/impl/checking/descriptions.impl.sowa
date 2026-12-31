fn check_docs(s: State, project: load.Project) -> State
  var out = s
  for doc in project.docs
    for x in doc.refs
      if not symbol_exists(out.env, x.name)
        text = "odnośnik {" + x.name + "} nie wskazuje typu ani funkcji"
        out = err_in(out, project.docs_dir + "/" + doc.rel, x.line, text)
  return out

fn check_directives(s: State, project: load.Project, file: SourceFile, given: List<Directive>, order: List<OrderLine>) -> State
  var out = s
  for d in given
    out = check_directive(out, project, file, d)
    if d.kind == "desc" && d.lines > 3
      out = warn_in(out, file.path, d.line, "desc ma " + to_string(d.lines) + " linie; dłuższy opis należy do docs/")
  ranks = ["desc", "doc", "why", "example", "property", "proof"]
  var last = 0
  for x in order
    rank = rank_of(ranks, x.kind)
    if rank >= 0
      if rank < last
        start = "`" + x.kind + "` stoi po `" + at(ranks, last) + "`; kolejność to "
        out = err(out, x.line, start + join(ranks, ", "))
      else
        last = rank
  return out

fn rank_of(items: List<String>, item: String) -> Int
  var i = 0
  while i < len(items)
    if at(items, i) == item
      return i
    i = i + 1
  return -1

fn check_directive(s: State, project: load.Project, file: SourceFile, d: Directive) -> State
  match d.kind
    "doc" => return check_doc_target(s, project, d.text, d.line)
    "why" => return check_doc_target(s, project, d.text, d.line)
    "desc" =>
      var out = s
      for name in brace_refs(d.text)
        if not symbol_exists(s.env, names.full(file, name)) && not symbol_exists(s.env, name)
          out = err(out, d.line, "desc odwołuje się do {" + name + "}, którego nie ma")
      return out
    _ => return s

fn check_doc_target(s: State, project: load.Project, text: String, line: Int) -> State
  target = trim(text)
  path = at(split(target, "#"), 0)
  place = project.docs_dir + "/" + path
  found = project.docs.filter(x => x.rel == path)
  if len(found) == 0
    return err(s, line, "nie ma pliku " + place)
  anchor = drop_prefix(target, path + "#")
  if path == target || contains(at(found, 0).anchors, anchor)
    return s
  return err(s, line, place + " nie ma nagłówka #" + anchor)

fn symbol_exists(env: names.Env, name: String) -> Bool
  known = names.is_type(env, name) || has_key(env.variants, name) || has_key(env.fns, name)
  return known || names.builtin_fn(name) is not NoKey

fn brace_refs(text: String) -> List<String>
  cs = chars(text)
  var out = []
  var in_code = false
  var i = 0
  while i < len(cs)
    c = at(cs, i)
    i = i + 1
    if c == "`"
      in_code = not in_code
    if c == "{" && not in_code
      name = name_from(cs, i)
      end = i + len(name)
      if len(name) > 0 && end < len(cs) && at(cs, end) == "}"
        out = out + [join(name, "")]
  return out

fn name_from(cs: List<String>, start: Int) -> List<String>
  var name = []
  var i = start
  while i < len(cs) && (syntax.is_letter_or_digit(at(cs, i)) || at(cs, i) == "_" || at(cs, i) == ".")
    name = name + [at(cs, i)]
    i = i + 1
  return name

fn check_sizes(s: State, project: load.Project, d: FnDecl) -> State
  var out = s
  count = len(d.examples) + len(d.properties)
  if count > 3
    start = d.name + " ma " + to_string(count) + " przykładów, property i proof; więcej niż 3 zwykle znaczy, że"
    text = start + " reguła należy do docs/, a dalsze przypadki do " + project.tests_dir + "/"
    out = warn_in(out, out.path, d.line, text)
  for x in d.examples
    if x.lines > 5
      start = "przykład ma " + to_string(x.lines) + " linii; dłuższe scenariusze należą do docs/ albo do bloku `test`"
      out = warn_in(out, out.path, x.line, start + " w " + project.tests_dir + "/")
  return out
