fn rust_call() -> String
  return "rust:"

fn rust_bodies(project: Project, first_id: Int) -> RustBodies
  var written = empty_map()
  for d in decls(project.files.filter(f => f.is_impl))
    written = put(written, d.name, true)
  var id = first_id
  for f in project.files
    if not f.is_impl && f.module == project.name
      var items = []
      for d in decls([f])
        if not has_key(written, d.name)
          items = items + [with_call(d, id)]
          id = id + len(d.params) + 1
      file = SourceFile(path: f.path, module: f.module, is_impl: true, is_lib: false, header: [], items: items, tests: [], stray: [])
      return RustBodies(files: [file], next_id: id)
  return RustBodies(files: [], next_id: id)

fn decls(sources: List<SourceFile>) -> List<FnDecl>
  var out = []
  for f in sources
    for item in f.items
      match item
        FnDecl d => out = out + [d]
        TypeDecl => _ = item
  return out

fn with_call(d: FnDecl, first_id: Int) -> FnDecl
  var args = []
  for p in d.params
    value = Expr(kind: Ident(name: p.name), line: d.line, id: first_id + len(args) + 1)
    args = args + [Arg(name: NoName, value: value)]
  call = Expr(kind: Call(name: rust_call() + d.name, args: args), line: d.line, id: first_id)
  body = Body(steps: [ReturnStmt(value: call, line: d.line)])
  return d with directives: [], examples: [], properties: [], order: [], body: body

fn rust_rules(project: Project) -> List<Diag>
  var out = []
  match project.rust
    NoRust => return []
    RustCode r =>
      if not r.locked
        message = "nie ma rust/Cargo.lock; utwórz go: cargo generate-lockfile --manifest-path rust/Cargo.toml"
        out = [Diag(file: "rust/Cargo.toml", line: 0, message: message)]
  env = names.build(project.files + project.lib_files)
  for f in project.files
    if f.is_impl
      message = "kod tej biblioteki jest w rust/, więc " + project.impl_dir + "/ musi być puste"
      out = out + [Diag(file: f.path, line: 0, message: message)]
    else
      for d in decls([f])
        if f.module != project.name
          message = d.name + " jest w Ruście, więc musi stać w " + project.src_dir + "/" + project.name + ".sowa"
          out = out + [Diag(file: f.path, line: d.line, message: message)]
        else
          out = out + bad_signature(env, f.path, d)
  return out

fn crosses(env: names.Env, shape: TypeExpr) -> Bool
  return contains(["Int", "Float", "Bool", "String", "Bytes"], names.flatten(env, shape).base)

fn is_cap(shape: TypeExpr) -> Bool
  match shape
    NamedType t => return names.is_cap(t.name)
    UnionType => return false

// Najwyżej jeden błąd na funkcję: pierwszy zły parametr albo wynik. Uprawnienia zgłasza już library_rules.
fn bad_signature(env: names.Env, path: String, d: FnDecl) -> List<Diag>
  start = "funkcja w Ruście może mieć na razie tylko Int, Float, Bool, String i Bytes"
  for p in d.params
    if not is_cap(p.shape) && not crosses(env, p.shape)
      return [Diag(file: path, line: p.line, message: start + ", a " + p.name + " ma typ " + names.type_text(p.shape))]
  match d.result
    NoType => return [Diag(file: path, line: d.line, message: d.name + " jest w Ruście, więc musi coś zwracać")]
    TypeExpr result =>
      var values = 0
      for t in names.alts(result)
        if crosses(env, t)
          values = values + 1
        else
          for n in names.leaves(env, t)
            if crosses(env, names.named(n))
              values = values + 1
            else if names.is_type(env, n) || names.variant_fields(env, n) is not NoKey
              message = start + " i błędy bez pól, a " + d.name + " zwraca " + n
              return [Diag(file: path, line: d.line, message: message)]
      if values == 1
        return []
      message = d.name + " jest w Ruście, więc jej wynik to jeden typ i ewentualnie błędy, a jest " + names.type_text(result)
      return [Diag(file: path, line: d.line, message: message)]

fn rust_warnings(project: Project) -> List<Diag>
  var out = []
  if project.rust is not NoRust
    out = [Diag(file: "rust/Cargo.toml", line: 0, message: danger(project.name, project))]
  for e in section(project.toml, "libraries")
    for l in project.libs
      if l.name == e.key && l.proj.rust is not NoRust
        out = out + [Diag(file: "sowa.toml", line: e.line, message: danger(l.name, l.proj))]
  return out

fn danger(name: String, library: Project) -> String
  code = library.impl_dir + "/" + library.name + ".sw"
  spec = library.src_dir + "/" + library.name + ".sowa"
  risk = " jest w Ruście, więc jest niebezpieczna: może czytać pliki i łączyć się z siecią, a kompilator tego nie sprawdza\n"
  advice = "    bezpieczniej napisać ją w Sowie: zamiast rust/ zrób " + code + ", a " + spec + " zostaje bez zmian (docs/biblioteki.md)"
  return "biblioteka " + name + risk + advice

fn rust_library(project: Project) -> String | NoKey
  for l in project.libs
    if l.proj.rust is not NoRust
      return l.name
  return NoKey
