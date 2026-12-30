fn check(project: load.Project, env: names.Env) -> Checked
  idle = LiteralPass(active: false, found: no_literals(), grown: empty_map(), wanted: empty_map())
  var s = check_signatures(new_state(env, idle), project)
  s = check_tests(check_docs(check_resources(s, project), project), project)
  for file in project.files
    s = s with path: file.path
    for item in file.items
      match item
        FnDecl d => s = check_fn(s, project, file, d)
        TypeDecl t => s = check_type_decl(check_directives(s, project, file, t.directives, []), t)
    for d in file.header
      s = check_directive(s, project, file, d)
    for d in file.stray
      s = err(s, d.line, "`" + d.kind + "` bez typu ani funkcji pod spodem")
  return Checked(errors: s.errors + s.mixes.map(m => m.diag), warnings: s.warnings)

fn check_fn(s: State, project: load.Project, file: SourceFile, d: FnDecl) -> State
  var out = check_directives(check_fn_types(s, d), project, file, d.directives, d.order)
  out = check_sizes(out, project, d)
  match d.body
    Body b =>
      out = in_params(out, d.params) with owner: d.name, result: d.result, body: b.steps, matched: []
      out = close_scope(check_steps(out, b.steps), 0)
      out = check_names(out, project, file) with owner: "", result: NoType, body: []
    NoBody => out = out
  return check_proofs(out, d)

// Nazwy zmiennych i parametrów po całej funkcji.
fn check_names(s: State, project: load.Project, file: SourceFile) -> State
  libs = project.libs.map(l => l.name)
  done = s.scopes.done
  var out = s
  for v in done
    if contains(libs, v.name)
      out = err(out, v.line, v.name + " to nazwa biblioteki z [libraries]; zmień nazwę")
    if contains(project.dirs, v.name)
      out = err(out, v.line, v.name + " to nazwa katalogu w " + project.src_dir + "/; zmień nazwę")
    // Łączenie bibliotek zmienia nazwy wariantów i nie rozróżnia zmiennych.
    if has_key(out.env.variants, names.full(file, v.name)) && (names.dir_of(file) != "" || load.is_library(project))
      out = err(out, v.line, v.name + " to nazwa wariantu; zmień nazwę zmiennej")
    if not v.used && not starts_with(v.name, "_")
      out = warn_in(out, out.path, v.line, v.name + " nie jest używane")
  return out
