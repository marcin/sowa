fn check_tests(s: State, project: load.Project) -> State
  caps = scenery(s.env)
  var out = s
  for file in project.tests
    out = out with path: file.path
    for item in file.items
      match item
        FnDecl d => out = check_tested(out, project, file, d, caps)
        TypeDecl => out = out
    var lines = empty_map()
    for t in file.tests
      match get(lines, t.name)
        Int old =>
          start = "test o tym opisie stoi już w linii " + to_string(old)
          out = err(out, t.line, start + "; opisy odróżniają testy w raportach")
        NoKey => out = out
      lines = put(lines, t.name, t.line)
      out = check_steps(in_params(out, caps), t.steps)
  return check_whole_program(out, project)

fn check_tested(s: State, project: load.Project, file: SourceFile, d: FnDecl, caps: List<Param>) -> State
  var out = check_test_fn(s, project, file, d)
  for x in d.examples
    out = check_steps(in_params(out, caps), x.steps)
  return check_proofs(out, d)

fn check_proofs(s: State, decl: FnDecl) -> State
  var out = s
  for p in decl.properties
    if p.proof
      out = check_expr(in_params(out, decl.params), p.test)
      out = want_bool(in_params(out, decl.params), p.test, "twierdzenie", p.line)
  return out

// `fn` w tests/ to ta sama sygnatura co w src/, a pod nią same testy.
fn check_test_fn(s: State, project: load.Project, file: SourceFile, d: FnDecl) -> State
  match names.find_fn(s.env, d.name)
    names.FnEntry f =>
      if f.file.is_lib
        return err(s, d.line, d.name + " jest z biblioteki; jej testy należą do biblioteki")
      match f.spec
        names.FnSource spec => return check_test_spec(s, project, file, d, spec)
        names.NoFn =>
          place = project.impl_dir + "/" + f.file.module + ".sw"
          return err(s, d.line, d.name + " jest prywatna w " + place + ", więc jej testy należą właśnie tam")
    NoKey => return err(s, d.line, "w " + project.src_dir + "/ nie ma funkcji " + d.name)

fn check_test_spec(s: State, project: load.Project, file: SourceFile, d: FnDecl, spec: names.FnSource) -> State
  var out = s
  home = "/" + spec.file.module
  want = names.signature(spec.decl)
  have = names.signature(d)
  if spec.file.module != file.module
    start = d.name + " jest w " + spec.file.path + ", więc jej testy należą do "
    out = err(out, d.line, start + project.tests_dir + home + ".sowa")
  else if want != have
    start = "sygnatura różni się od specyfikacji (" + spec.file.path + ":" + to_string(spec.decl.line) + "):\n  "
    out = err(out, d.line, start + project.src_dir + ": " + want + "\n  " + project.tests_dir + ": " + have)
  if d.body is Body
    out = err(out, d.line, "ciało " + d.name + " należy do " + project.impl_dir + home + ".sw; tu są same testy")
  if len(d.directives) > 0
    x = at(d.directives, 0)
    out = err(out, x.line, "`" + x.kind + "` należy do " + spec.file.path + "; tu są same testy")
  if len(d.examples) + len(d.properties) == 0
    out = err(out, d.line, "pod " + d.name + " nie ma żadnego testu: dopisz `example` albo `property`")
  return out

// ---------- run_main ----------

// run_main potrzebuje main i zasobu testowego dla każdego parametru main.
fn check_whole_program(s: State, project: load.Project) -> State
  calls = main_calls(s.env, project)
  if len(calls) == 0
    return s
  place = at(calls, 0)
  var out = s with path: place.file
  no_main = "run_main uruchamia funkcję main, a ten projekt jej nie ma"
  main_fn = names.find_fn(s.env, "main") as names.FnEntry or return err(out, place.line, no_main)
  given = resource_names(project, "resources.test")
  for x in main_fn.decl.params
    if cap_of(x.shape) == "Server"
      start = "run_main nie uruchomi main z serwerem (" + x.name + ": Server), bo serwer działa bez końca"
      return err(out, place.line, start + "; testuj funkcję, która obsługuje żądanie")
    if not contains(given, x.name)
      start = "run_main uruchamia main, a main dostaje " + x.name + ": " + names.type_text(x.shape)
      out = err(out, place.line, start + ", którego nie ma w [resources.test] w sowa.toml")
  return out

fn main_calls(env: names.Env, project: load.Project) -> List<Diag>
  if has_key(env.fns, "run_main")
    return []
  var out = []
  for f in env.fn_list
    for x in [f.spec, f.imp]
      match x
        names.FnSource source => out = fn_main_calls(out, source.file.path, source.decl)
        names.NoFn => out = out
  for file in project.tests
    for item in file.items
      match item
        FnDecl d => out = fn_main_calls(out, file.path, d)
        TypeDecl => out = out
    for t in file.tests
      out = add_main_calls(out, file.path, t.steps)
  for doc in project.docs
    for b in doc.blocks
      match b.steps
        load.DocBody body => out = add_main_calls(out, project.docs_dir + "/" + doc.rel, body.steps)
        load.DocError => out = out
  return out

fn fn_main_calls(found: List<Diag>, file: String, d: FnDecl) -> List<Diag>
  var out = found
  for x in d.examples
    out = add_main_calls(out, file, x.steps)
  for p in d.properties
    out = add_main_calls(out, file, [ExprStmt(value: p.test, line: p.line)])
  return out

fn add_main_calls(found: List<Diag>, file: String, steps: List<Stmt>) -> List<Diag>
  return found + calls_in(steps).filter(c => c.name == "run_main").map(c => diag(file, c.line, ""))

fn resource_names(project: load.Project, section: String) -> List<String>
  return load.section(project.toml, section).map(e => e.key)
