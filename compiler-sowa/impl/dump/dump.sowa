type DumpError
  message: String

fn run(terminal: Terminal, files: Files, templates: Files, output: ExecutableFiles, words: List<String>)
  match words
    ["image", path, out] =>
      match write_image(files, templates, output, path, out)
        FileSaved => return
        image.BadImage bad => fail(terminal, bad.message, 1)
        FileError => fail(terminal, "nie można czytać " + path + " albo zapisać " + out, 1)
    _ =>
      if len(words) < 2
        fail(terminal, "użycie: sowa dump ETAP ŚCIEŻKA…", 2)
      for path in drop_first(words, 1)
        match dump(at(words, 0), path, files)
          String text => terminal.write(text)
          DumpError e => fail(terminal, e.message, 1)

fn fail(terminal: Terminal, message: String, code: Int)
  terminal.write_error(message + "\n")
  terminal.exit(code)

// Etapy z kodem pośrednim biorą go z projektu albo z pliku, który zapisał `sowa dump ir`.
fn dump(stage: String, path: String, files: Files) -> String | DumpError
  file_stages = ["tokens", "tree", "exprs", "block"]
  ir_stages = ["ir", "tidy", "code"]
  project_stages = ["project", "load", "names", "types", "check", "uses", "errors", "moves", "data"]
  if contains(file_stages, stage) || (contains(ir_stages, stage) && files.list(path) is FileError)
    match files.read(path)
      String source => return dump_file(stage, source, path)
      _ => return "błąd: " + path + ": nie da się przeczytać\n"
  if not contains(project_stages + ir_stages, stage)
    return DumpError(message: "nieznany etap " + stage + "; są: " + join(file_stages + project_stages + ir_stages, ", ") + ", image")
  match load.find_root(path, files)
    NoKey => return DumpError(message: "nie ma sowa.toml w " + path + " ani wyżej")
    String root =>
      match load.load(root, files)
        load.NotLoaded e => return lines("błąd", e.diags)
        load.Project p => return try dump_project(stage, p, names.build(p.files + p.lib_files), files)

fn drop_first(words: List<String>, count: Int) -> List<String>
  var rest = []
  var i = count
  while i < len(words)
    rest = rest + [at(words, i)]
    i = i + 1
  return rest

// Wynik etapu dla jednego pliku, taki jak z `sowa dump`.
fn dump_file(stage: String, source: String, path: String) -> String
  dirs = split(path, "/")
  tests = contains(dirs, "tests") && not contains(path, "tests/natywny")
  if stage == "tokens"
    match syntax.show_tokens(source, path, tests)
      String text => return text
      Diag d => return "błąd: " + names.diag_text(d) + "\n"
  if contains(["ir", "tidy", "code"], stage)
    match irtext.read_funcs(source)
      irtext.BadIr bad => return stage + ": zła linia: " + bad.line + "\n"
      List funcs => return ir_text(stage, funcs)
  if stage == "block"
    match syntax.parse_block(source, path, 1, 0)
      syntax.ParsedBlock b => return exprs_text(b.steps)
      Diag d => return "błąd: " + names.diag_text(d) + "\n"
  match parse(source, path, tests, contains(dirs, "impl"))
    syntax.ParsedFile p =>
      if stage == "exprs"
        return file_exprs(p.file)
      return syntax.show_tree(p.file)
    Diag d => return "błąd: " + names.diag_text(d) + "\n"

fn parse(source: String, path: String, tests: Bool, is_impl: Bool) -> syntax.ParsedFile | Diag
  if tests
    return syntax.parse_tests(source, path, "m", 0)
  return syntax.parse_file(source, path, "m", is_impl, 0)

// Wyrażenia z przykładów, treści funkcji i testów, po jednym w linii.
fn file_exprs(file: SourceFile) -> String
  var out = ""
  for item in file.items
    match item
      FnDecl d =>
        for x in d.examples
          out = out + exprs_text(x.steps)
        match d.body
          Body b => out = out + exprs_text(b.steps)
          NoBody => _ = d
      TypeDecl => _ = item
  for t in file.tests
    out = out + exprs_text(t.steps)
  return out

fn exprs_text(steps: List<Stmt>) -> String
  return join(syntax.exprs(steps).map(x => to_string(x.line) + " " + names.quote(names.expr_text(x)) + "\n"), "")

// Wynik etapu dla projektu, taki jak z `sowa dump`.
fn dump_project(stage: String, p: load.Project, env: names.Env, files: Files) -> String | DumpError
  match stage
    "project" => return join((p.files + p.tests + p.lib_files).map(f => syntax.show_tree(f)), "")
    "load" => return loaded(p)
    "names" => return lines("nazwy", env.diags)
    "types" => return types_text(p, env)
    "check" => return dump_check(p, env)
    "uses" => return lines("błąd", checking.uses(env) + checking.test_uses(p, env, checking.resource_names(p, "resources.test")))
    "errors" =>
      match checking.problems(p, env, [], false)
        checking.BrokenLibraries broken => return lines("błąd", broken.errors)
        checking.Checked done => return lines("uwaga", done.warnings) + lines("błąd", done.errors)
    "moves" => return moves.dump(env)
    _ =>
      match lower.lower_program(p, env, checking.resource_names(p, "resources"), [], true, builder.helper_names(), files)
        lower.CannotLower e => return DumpError(message: e.text)
        lower.Lowered l =>
          match stage
            "data" => return data_text(l.program)
            "code" => return ir_text(stage, tidy.tidy_funcs(l.program.funcs))
            _ => return ir_text(stage, l.program.funcs)

fn ir_text(stage: String, funcs: List<MaybeFunc>) -> String
  match stage
    "tidy" => return irtext.show_funcs(tidy.tidy_funcs(funcs))
    "code" => return machine.code_text(machine.assemble(funcs, builder.helpers()))
    _ => return irtext.show_funcs(funcs)

fn data_text(p: Program) -> String
  places = p.places.map(f => "(" + to_string(f.offset) + ", " + to_string(f.id) + ")")
  return hex_lines(p.data) + "ones " + to_string(p.ones) + "\nfns [" + join(places, ", ") + "]\n"

fn hex_lines(b: Bytes) -> String
  text = to_hex(b)
  var out = ""
  var line = ""
  for c in chars(text)
    line = line + c
    if len(line) == 64
      out = out + line + "\n"
      line = ""
  if line != ""
    out = out + line + "\n"
  return out

fn dump_check(p: load.Project, env: names.Env) -> String
  done = checking.check(p, env)
  libs = join(p.libs.map(l => lines("biblioteka", checking.library_errors(l))), "")
  return libs + lines("nazwy", env.diags) + lines("uwaga", done.warnings) + lines("błąd", done.errors)

fn lines(kind: String, found: List<Diag>) -> String
  return join(found.map(d => kind + ": " + names.diag_text(d) + "\n"), "")

// To, czego nie ma w `project`: sowa.toml, docs/, CODEOWNERS i biblioteki.
fn loaded(p: load.Project) -> String
  var out = ["projekt " + p.name + " przypadki " + to_string(p.cases) + " biblioteka " + to_string(load.is_library(p))]
  out = out + ([p.src_dir, p.impl_dir, p.docs_dir, p.tests_dir] + p.dirs).map(d => "katalog " + d)
  for name in keys(p.toml)
    out = out + ["[" + name + "]"] + load.section(p.toml, name).map(e => to_string(e.line) + " " + e.key + " " + value_text(e.value))
  out = out + p.codeowners.map(r => "właściciele " + r.pattern + " " + join(r.words, "|"))
  out = out + p.gitattributes.map(r => "atrybuty " + r.pattern + " " + join(r.words, "|"))
  for d in p.docs
    out = out + ["dokument " + d.rel, "kotwice " + join(d.anchors, "|")]
    out = out + d.headings.map(h => "nagłówek " + to_string(h.line) + " " + h.name) + d.refs.map(r => "odnośnik " + to_string(r.line) + " " + r.name)
    for b in d.blocks
      out = out + ["blok " + to_string(b.line), b.code, steps_text(d.rel, b)]
  text = join(out.map(line => line + "\n"), "") + join(load.library_rules(p).map(d => "zasada: " + names.diag_text(d) + "\n"), "")
  return text + join(p.libs.map(l => library_text(l)), "")

fn library_text(l: load.Library) -> String
  trees = (l.proj.files + l.proj.tests).map(f => syntax.show_tree(f))
  return "biblioteka " + l.name + " " + l.path + "\n" + loaded(l.proj) + join(trees, "")

// Bez ostatniego końca linii.
fn steps_text(path: String, block: load.DocBlock) -> String
  match block.steps
    load.DocError e => return "błąd: " + names.diag_text(e.diag)
    load.DocBody b =>
      test = TestDecl(name: "", line: block.line, steps: b.steps, lines: 0)
      file = SourceFile(path: path, module: "", is_impl: false, is_lib: false, header: [], items: [], tests: [test], stray: [])
      parts = split(syntax.show_tree(file), "\n")
      return at(parts, 0) + "\n" + at(parts, 1)

fn value_text(value: load.TomlValue) -> String
  match value
    load.TomlText t => return "\"" + t.text + "\""
    load.TomlInt n => return to_string(n.value)
    load.TomlBool b => return to_string(b.value)
    load.TomlList l => return "[" + join(l.items.map(v => value_text(v)), ", ") + "]"
    load.TomlTable t => return "{" + join(t.fields.map(f => f.name + " = " + value_text(f.value)), ", ") + "}"

// Nazwy z Env i typy z sygnatur po rozwinięciu.
fn types_text(p: load.Project, env: names.Env) -> String
  var out = []
  for n in sorted(keys(env.types))
    match names.find_type(env, n)
      names.TypeEntry t => out = out + ["typ " + n + " " + t.file.path + ":" + to_string(t.decl.line) + " " + fields_text(names.record_fields(env, n))]
      NoKey => out = out + ["typ " + n + " ?"]
  for n in sorted(keys(env.variants))
    match names.find_variant(env, n)
      names.VariantEntry v => out = out + ["wariant " + n + " " + v.file + ":" + to_string(v.line) + " " + fields_text(names.variant_fields(env, n))]
      NoKey => out = out + ["wariant " + n + " ?"]
  all = sorted(keys(env.fns))
  for f in env.fn_list
    parts = split(f.decl.name, ".")
    marks = [f.file.is_lib, f.spec is names.NoFn, f.body is Body].map(b => to_string(b))
    hint = names.hint(at(parts, len(parts) - 1), all)
    out = out + ["funkcja " + f.decl.name + " " + f.file.module + " " + join(marks, " ") + hint, names.signature(f.decl)]
  var lines = []
  for f in p.files + p.tests + p.lib_files
    for item in f.items
      match item
        TypeDecl t =>
          match t.body
            Rhs r => lines = lines + r.alts.map(a => type_line(env, a))
            RecordBody r => lines = lines + r.fields.map(x => type_line(env, x.shape))
        FnDecl d =>
          lines = lines + d.params.map(x => type_line(env, x.shape))
          match d.result
            TypeExpr t => lines = lines + [type_line(env, t)]
            _ => _ = d
    for n in load.file_nodes(f)
      match n
        load.ExprNode e =>
          rest = join(names.try_rest(env, e.expr).map(t => names.type_text(t)), "|")
          lines = lines + [to_string(e.expr.line) + " " + names.expr_text(e.expr) + " -> " + rest]
        _ => lines = lines
  return join((out + sorted(lines)).map(line => line + "\n"), "")

fn sorted(all: List<String>) -> List<String>
  return sort_by(all, x => x)

fn fields_text(fields: List<String> | NoKey) -> String
  match fields
    NoKey => return "-"
    List fs => return "(" + join(fs, ", ") + ")"

fn type_line(env: names.Env, shape: TypeExpr) -> String
  flat = names.flatten(env, shape)
  conds = join(flat.conds.map(c => names.expr_text(c)), "; ")
  return names.type_text(shape) + ": " + join(names.leaves(env, shape), "|") + " " + to_string(names.is_refine(env, shape)) + " " + flat.base + " " + conds

// Plik z `sowa dump image`: rodzaj szablonu, miejsca na funkcje, dane, pusta linia i rozkazy.
fn write_image(files: Files, templates: Files, output: ExecutableFiles, path: String, out: String) -> FileSaved | FileError | image.BadImage
  var kind = image.Mini as image.Kind
  var places = []
  var starts = empty_map()
  var data = []
  var words = []
  var in_code = false
  var count = 0
  var line = 0
  for t in try files.lines(path)
    if line == 0
      if t == "Full"
        kind = image.Full
    else if line == 1
      count = int(t)
    else if line < 2 + count
      parts = split(t, " ")
      places = places + [FnPlace(offset: int(at(parts, 0)), id: line)]
      if int(at(parts, 1)) >= 0
        starts = put(starts, line, int(at(parts, 1)))
    else if t == ""
      in_code = true
    else
      more = hex_bytes(t)
      if in_code
        var k = 0
        while k < len(more)
          low = at(more, k) + 256 * at(more, k + 1)
          words = words + [low + 65536 * (at(more, k + 2) + 256 * at(more, k + 3))]
          k = k + 4
      else
        data = data + more
    line = line + 1
  template = try image.read_template(templates, ".", kind)
  ready = image.placed(bytes(data), places, starts)
  return try output.write(out, try image.linked(template, words, ready, at(split(out, "/").reverse(), 0)))

fn int(t: String) -> Int
  match parse_int(t)
    Int n => return n
    NotANumber => return 0

fn hex_bytes(t: String) -> List<Int>
  var out = []
  var high = -1
  for c in chars(t)
    digit = len(at(split("0123456789abcdef", c), 0))
    if high < 0
      high = digit
    else
      out = out + [16 * high + digit]
      high = -1
  return out
