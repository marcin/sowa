fn problems(project: load.Project, env: names.Env, docs: List<Diag>, tests: Bool) -> Checked | BrokenLibraries
  var broken = []
  for l in project.libs
    broken = broken + library_errors(l)
  if len(broken) > 0
    return BrokenLibraries(errors: broken)
  var found = env.diags + uses(env)
  if tests
    found = found + test_uses(project, env, resource_names(project, "resources.test"))
  done = check(project, env)
  review = check_review(project)
  return Checked(errors: in_order(found + done.errors + review.errors), warnings: load.rust_warnings(project) + done.warnings + docs + review.warnings)

// Według pliku i linii, a w jednej linii w kolejności znalezienia. Powtórzenia obok siebie wypadają.
fn in_order(found: List<Diag>) -> List<Diag>
  var out = []
  var last = Diag(file: "", line: 0, message: "")
  for d in sort_by(sort_by(found, x => x.line), x => x.file)
    if d != last
      out = out + [d]
    last = d
  return out

fn library_errors(library: load.Library) -> List<Diag>
  env = names.build(library.proj.files + library.proj.lib_files)
  found = env.diags + uses(env) + test_uses(library.proj, env, []) + check(library.proj, env).errors
  // Biblioteka w Ruście ma deklaracje dwa razy: ze specyfikacji i z dopisanym ciałem.
  return distinct(found).map(d => d with file: library.path + "/" + d.file)
