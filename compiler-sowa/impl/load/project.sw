fn load(root: String, files: Files) -> Project | LoadError
  wrong = misplaced(root, files)
  if len(wrong) > 0
    return NotLoaded(diags: wrong)
  read = try read_project(root, 1, files)
  // Własne [libraries] biblioteki zgłasza library_rules.
  if is_library(read.project)
    return with_rust(with_literals(read), read.next_id).project
  return with_literals(try attach_libraries(read, files))

// next_id to pierwszy wolny Expr.id, a reals mówi, że gdzieś mogą stać Float albo Money.
type Read
  project: Project
  next_id: Int
  reals: Bool

// Plik z kodem nazywa się jak plik ze specyfikacją, więc różni je rozszerzenie. Testy mają .sowa,
// bo chroni je zatwierdzenie, tak jak specyfikację.
fn source_extension(is_impl: Bool) -> String
  if is_impl
    return "sw"
  return "sowa"

// Plik z rozszerzeniem z innego katalogu nie wczytałby się i nic by o tym nie mówiło.
fn misplaced(root: String, files: Files) -> List<Diag>
  toml = read_toml(root, files) as Map<String, List<TomlEntry>> or empty_map()
  var out = misplaced_in(root, "", toml, files)
  for e in section(toml, "libraries")
    match library_dir(e.value)
      LibraryDir d =>
        path = d.path
        lib = plain(under(root, path))
        lib_toml = read_toml(lib, files) as Map<String, List<TomlEntry>> or empty_map()
        out = out + misplaced_in(lib, path, lib_toml, files)
      NoKey => _ = e
  return out

// path to ścieżka biblioteki z sowa.toml, a w samym projekcie pusty tekst.
fn misplaced_in(root: String, path: String, toml: Map<String, List<TomlEntry>>, files: Files) -> List<Diag>
  var out = []
  for key in ["src", "impl", "tests"]
    dir = setting(toml, key, key)
    place = under(root, clean(dir))
    shown = clean(under(path, dir))
    out = out + misplaced_files(place, shown, key == "impl", files)
  return out

fn misplaced_files(place: String, shown: String, is_impl: Bool, files: Files) -> List<Diag>
  right = "." + source_extension(is_impl)
  wrong = "." + source_extension(not is_impl)
  var dir = shown
  while without_end(without_end(dir, "/."), "/") != dir
    dir = without_end(without_end(dir, "/."), "/")
  if dir == ""
    dir = "."
  // Przy src = "." w środku mogą leżeć inne projekty; każdy sprawdza swoje pliki sam.
  names_there = walk(place, source_extension(not is_impl), files).filter(name => not in_other_project(place, name, files))
  return names_there.map(name => misplaced_diag(under(shown, name), dir, wrong, right))

fn misplaced_diag(path: String, dir: String, wrong: String, right: String) -> Diag
  start = "pliki w " + dir + "/ mają rozszerzenie " + right + "; zmień nazwę na "
  return Diag(file: path, line: 0, message: start + without_end(path, wrong) + right)

fn in_other_project(place: String, name: String, files: Files) -> Bool
  var dir = place
  for x in but_last(segments(name))
    dir = under(dir, x)
    if is_project(dir, files)
      return true
  return false

fn find_root(start: String, files: Files) -> String | NoKey
  match files.list(parent(start))
    List names_there =>
      if files.list(start) is FileError && not contains(names_there, last_part(start))
        return NoKey
    FileError => return NoKey
  var at_dir = start
  while not is_project(at_dir, files)
    if at_dir == "." || at_dir == ""
      return NoKey
    at_dir = parent(at_dir)
  return at_dir

fn is_project(dir: String, files: Files) -> Bool
  match files.list(dir)
    List found => return contains(found, "sowa.toml")
    FileError => return false

fn parent(path: String) -> String
  parts = segments(path)
  if len(parts) < 2
    return "."
  return join(but_last(parts), "/")

fn last_part(path: String) -> String
  parts = segments(path)
  if len(parts) == 0
    return ""
  return at(parts, len(parts) - 1)

fn but_last(parts: List<String>) -> List<String>
  var out = []
  for p in parts
    if len(out) + 1 < len(parts)
      out = out + [p]
  return out

// Pliki z katalogu i podkatalogów, ze ścieżkami od `dir`.
fn walk(dir: String, extension: String, files: Files) -> List<String>
  var out = []
  match files.list(dir)
    FileError => return []
    List found =>
      for name in sort_by(found.map(x => without_end(x, "/")), x => x)
        path = under(dir, name)
        if contains(found, name + "/") || (not has_extension(name, extension) && files.list(path) is List<String>)
          out = out + walk(path, extension, files).map(x => name + "/" + x)
        else if has_extension(name, extension)
          out = out + [name]
  return out

fn has_extension(name: String, extension: String) -> Bool
  parts = split(name, ".")
  return len(parts) > 1 && at(parts, len(parts) - 1) == extension && name != "." + extension

fn without_end(text: String, end: String) -> String
  parts = split(text, end)
  if len(parts) > 1 && at(parts, len(parts) - 1) == ""
    return join(but_last(parts), end)
  return text

fn under(dir: String, path: String) -> String
  if dir == "" || dir == "."
    return path
  if without_end(dir, "/") != dir
    return dir + path
  return dir + "/" + path

fn setting(toml: Map<String, List<TomlEntry>>, key: String, default: String) -> String
  for e in section(toml, "project")
    if e.key == key
      match e.value
        TomlText t => return t.text
        _ => return default
  return default

fn toml_diag(line: Int(α >= 0), message: String) -> Diag
  return Diag(file: "sowa.toml", line: line, message: message)

fn read_error(path: String, error: NotText | FileError, files: Files) -> String
  match error
    NotText => return "stream did not contain valid UTF-8"
    NoFile => return "No such file or directory (os error 2)"
    FileRefused =>
      if files.list(path) is List<String>
        return "Is a directory (os error 21)"
      return "Permission denied (os error 13)"

fn read_toml(root: String, files: Files) -> Map<String, List<TomlEntry>> | LoadError
  path = under(root, "sowa.toml")
  match files.read(path)
    String source =>
      match parse_toml(source)
        Map toml => return toml
        BadToml e => return NotLoaded(diags: [toml_diag(e.line, e.message)])
    NotText => return NotLoaded(diags: [toml_diag(0, read_error(path, NotText, files))])
    FileError e => return NotLoaded(diags: [toml_diag(0, read_error(path, e, files))])

fn read_project(root: String, first_id: Int, files: Files) -> Read | LoadError
  toml = try read_toml(root, files)
  src_dir = setting(toml, "src", "src")
  impl_dir = setting(toml, "impl", "impl")
  tests_dir = setting(toml, "tests", "tests")
  docs_dir = setting(toml, "docs", "docs")
  cases = read_cases(section(toml, "test"))
  var read = Sources(files: [], tests: [], diags: cases.diags, next_id: first_id, reals: false)
  for dir in [src_dir, impl_dir, tests_dir]
    read = read_sources(read, under(root, clean(dir)), clean(dir), dir == impl_dir, dir == tests_dir, files)
  docs = read_docs(root, docs_dir, read.next_id, files)
  if len(read.diags) > 0
    return NotLoaded(diags: read.diags)
  project = Project(
    root: root, name: setting(toml, "name", "app"), toml: toml, src_dir: src_dir, impl_dir: impl_dir, docs_dir: docs_dir,
    tests_dir: tests_dir, files: read.files, tests: read.tests, docs: docs.docs,
    codeowners: read_rules([".github/CODEOWNERS", "CODEOWNERS", "docs/CODEOWNERS"], root, files),
    gitattributes: read_rules([".gitattributes"], root, files), libs: [], lib_files: [], dirs: [], cases: cases.cases,
    kinds: static_kinds(toml, impl_dir, root, files), rust: NoRust
  )
  attached = with_main_resources(try attach_dirs(project))
  done = attached with rust: rust_code(attached, files)
  return Read(project: done, next_id: docs.next_id, reals: read.reals || docs.reals)

fn rust_code(project: Project, files: Files) -> MaybeRust
  if not is_library(project) || files.read(under(project.root, "rust/Cargo.toml")) is FileError
    return NoRust
  return RustCode(locked: files.read(under(project.root, "rust/Cargo.lock")) is not FileError)

// Po with_literals: dopisane funkcje powtarzają typy ze specyfikacji, więc `0.5` musi w nich już być Float.
fn with_rust(project: Project, first_id: Int) -> Read
  if project.rust == NoRust
    return Read(project: project, next_id: first_id, reals: false)
  bodies = rust_bodies(project, first_id)
  done = project with lib_files: bodies.files
  return Read(project: done, next_id: bodies.next_id, reals: false)

type Cases
  cases: Int
  diags: List<Diag>

// Sekcja [test]: ustawienia sowa test. Bez niej 10 przypadków: funkcja może być wolna, a te wywołania są automatyczne.
fn read_cases(entries: List<TomlEntry>) -> Cases
  var cases = 10
  var diags = []
  for e in entries
    if e.key != "cases"
      diags = diags + [toml_diag(e.line, "[test] " + e.key + ": nieznany klucz (cases)")]
    else
      given = int_value(e.value)
      if given > 0
        cases = given
      else
        diags = diags + [toml_diag(e.line, "[test] cases: oczekiwano: liczba całkowita od 1")]
  return Cases(cases: cases, diags: diags)

fn int_value(value: TomlValue) -> Int
  match value
    TomlInt n => return n.value
    _ => return 0

type Sources
  files: List<SourceFile>
  tests: List<SourceFile>
  diags: List<Diag>
  next_id: Int
  reals: Bool

fn read_sources(before: Sources, place: String, dir: String, is_impl: Bool, is_tests: Bool, files: Files) -> Sources
  var out = before
  extension = source_extension(is_impl)
  for name in walk(place, extension, files)
    path = under(dir, name)
    match files.read(under(place, name))
      String source =>
        id = out.next_id
        out = out with reals: out.reals || has_real(source)
        match (parse(source, path, without_end(name, "." + extension), is_impl, is_tests, id))
          syntax.ParsedFile p =>
            if is_tests
              out = out with tests: out.tests + [p.file], next_id: p.next_id
            else
              out = out with files: out.files + [p.file], next_id: p.next_id
          Diag d => out = out with diags: out.diags + [d]
      NotText => out = out with diags: out.diags + [Diag(file: path, line: 0, message: read_error(path, NotText, files))]
      FileError e => out = out with diags: out.diags + [Diag(file: path, line: 0, message: read_error(under(place, name), e, files))]
  return out

// Ścieżka z sowa.toml bez `./` na początku: tak stoi w komunikatach.
fn clean(dir: String) -> String
  if dir == "."
    return ""
  var out = dir
  while starts_with(out, "./")
    out = drop_prefix(out, "./")
    while starts_with(out, "/")
      out = drop_prefix(out, "/")
  return out

fn parse(source: String, path: String, module: String, is_impl: Bool, is_tests: Bool, id: Int) -> syntax.ParsedFile | Diag
  if is_tests
    return syntax.parse_tests(source, path, module, id)
  return syntax.parse_file(source, path, module, is_impl, id)

// Float i Money poza literałem z kropką biorą się z typu albo z funkcji.
fn has_real(source: String) -> Bool
  words = ["Float", "to_float", "parse_float", "sqrt", "Money", "to_money", "parse_money"]
  return len(words.filter(w => contains(source, w))) > 0

type Docs
  docs: List<DocFile>
  next_id: Int
  reals: Bool

fn read_docs(root: String, dir: String, first_id: Int, files: Files) -> Docs
  place = under(root, clean(dir))
  var docs = []
  var id = first_id
  var reals = false
  for name in walk(place, "md", files)
    source = files.read(under(place, name)) as String or ""
    read = read_doc(name, dir + "/" + name, source, id)
    id = read.next_id
    reals = reals || len(read.doc.blocks.filter(b => has_real(b.code))) > 0
    docs = docs + [read.doc]
  return Docs(docs: docs, next_id: id, reals: reals)

// Reguły z pierwszego pliku, który da się przeczytać.
fn read_rules(paths: List<String>, root: String, files: Files) -> List<PathRule>
  for path in paths
    match files.read(under(root, path))
      String source => return path_rules(source)
      NotText => _ = path
      FileError => _ = path
  return []

// Co leży pod każdym odcinkiem ścieżek `static`. Kończy się na pierwszym, który nie jest katalogiem.
fn static_kinds(toml: Map<String, List<TomlEntry>>, impl_dir: String, root: String, files: Files) -> Map<String, PathKind>
  var out = empty_map()
  for e in section(toml, "resources") + section(toml, "resources.test")
    path = toml_text(e.value, "static") as String or ""
    if starts_with(path, impl_dir + "/")
      var dir = impl_dir
      for x in split(drop_prefix(path, impl_dir + "/"), "/")
        kind = path_kind(under(root, dir), x, files)
        dir = dir + "/" + x
        out = put(out, dir, kind)
  return out

fn path_kind(dir: String, name: String, files: Files) -> PathKind
  match files.list(dir)
    FileError => return IsNothing
    List found =>
      if contains(found, name + "/")
        return IsDir
      if not contains(found, name)
        return IsNothing
      if files.list(under(dir, name)) is List<String>
        return IsLink
      return IsFile

// Zasób bez ustawień nie potrzebuje wpisu w sowa.toml: wystarcza parametr main w src/. Dopisany tu
// wpis ma linię 0. Main tylko z impl/ się nie liczy, bo jego uprawnień nikt nie zatwierdza.
fn with_main_resources(project: Project) -> Project
  var toml = project.toml
  var place = 0
  for p in main_params(project.files)
    shape = names.type_text(p.shape)
    // W testach zegar i losowanie potrzebują ustawień (now, seed), żeby wynik był zawsze ten sam.
    if contains(["Terminal", "Window", "Speaker", "Threads", "Clock", "Random"], shape)
      toml = add_resource(toml, "resources", p.name, shape, place)
    if contains(["Terminal", "Window", "Speaker", "Threads"], shape)
      toml = add_resource(toml, "resources.test", p.name, shape, place)
    place = place + 1
  return project with toml: sorted_sections(toml)

fn main_params(sources: List<SourceFile>) -> List<Param>
  for f in sources
    if not f.is_impl
      for item in f.items
        match item
          FnDecl d =>
            if d.name == "main"
              return d.params
          TypeDecl => _ = item
  return []

fn add_resource(toml: Map<String, List<TomlEntry>>, name: String, key: String, shape: String, place: Int) -> Map<String, List<TomlEntry>>
  entries = section(toml, name)
  if len(entries.filter(e => e.key == key)) > 0
    return toml
  value = TomlTable(fields: [TomlField(name: "type", value: TomlText(text: shape))])
  entry = TomlEntry(key: key, value: value, line: 0)
  var out = []
  for e in entries
    if len(out) == place
      out = out + [entry]
    out = out + [e]
  if len(out) == len(entries)
    out = out + [entry]
  return put(toml, name, out)

fn sorted_sections(toml: Map<String, List<TomlEntry>>) -> Map<String, List<TomlEntry>>
  var out = empty_map()
  for name in sort_by(keys(toml), k => k)
    out = put(out, name, section(toml, name))
  return out

// Katalogi w src/: nazwa z src/orders/total.sowa stoi w reszcie programu jako orders.total. Definicje
// z katalogu dostają nazwę z kropką, a następne etapy widzą zwykłe funkcje i typy.

fn attach_dirs(project: Project) -> Project | LoadError
  dirs = distinct(project.files.map(f => names.dir_of(f)).filter(d => d != ""))
  // `{orders.total}` to odnośnik tylko wtedy, gdy jest katalog orders.
  docs = project.docs.map(d => d with refs: d.refs.filter(r => is_reference(dirs, r.name)))
  diags = dir_problems(project)
  if len(diags) > 0
    return NotLoaded(diags: diags)
  if len(dirs) == 0
    return project with docs: docs
  root_files = project.files.filter(f => names.dir_of(f) == "")
  root = names_of(root_files, SpecFile, "")
  var known = nothing_known()
  for d in dirs
    known = add_names(known, d, dir_names(project, d, root, root_files))
  repeated = repeated_names(project, root, known)
  if len(repeated) > 0
    return NotLoaded(diags: repeated)
  checked = project with docs: docs, dirs: dirs
  wrong = all_misused(known, checked)
  if len(wrong) > 0
    return NotLoaded(diags: wrong)
  return qualify_all(known, checked)

fn is_reference(dirs: List<String>, name: String) -> Bool
  return not contains(name, ".") || contains(dirs, at(split(name, "."), 0))

fn dir_problems(project: Project) -> List<Diag>
  var out = []
  var dirs = []
  for f in project.files
    d = names.dir_of(f)
    root = root_dir(project, f)
    if len(split(f.module, "/")) > 2
      out = out + [Diag(file: f.path, line: 0, message: "w " + root + "/ jest tylko jeden poziom katalogów; przenieś plik do " + root + "/" + d + "/")]
    else if d != "" && not contains(dirs, d)
      if not good_name(d)
        message = "nazwa katalogu " + names.quote(d) + " musi składać się z małych liter a-z, cyfr i _, bo stoi w kodzie przed kropką"
        out = out + [Diag(file: f.path, line: 0, message: message)]
      // Przy powtórzonym wpisie wystarczy pierwszy.
      var reported = false
      for e in section(project.toml, "libraries")
        if e.key == d && not reported
          out = out + [toml_diag(e.line, d + " to także katalog " + root + "/" + d + "; nazwij bibliotekę inaczej: " + free_entry(project, e))]
          reported = true
      dirs = dirs + [d]
  for f in project.tests
    if len(split(f.module, "/")) > 2
      out = out + [Diag(file: f.path, line: 0, message: "w " + project.tests_dir + "/ jest tylko jeden poziom katalogów, tak jak w " + project.src_dir + "/")]
  return out

fn root_dir(project: Project, file: SourceFile) -> String
  if file.is_impl
    return project.impl_dir
  return project.src_dir

fn dir_names(project: Project, dir: String, root: Names, root_files: List<SourceFile>) -> Names
  own_files = project.files.filter(f => names.dir_of(f) == dir)
  defined = names_of(own_files, AnyFile, "")
  // Typy z src/ są potrzebne, żeby odróżnić je w unii od nowych wariantów.
  all = names_of(own_files + root_files, AnyFile, "")
  var variants = empty_map()
  for v in keys(all.variants)
    // Nazwa z kropką w unii to typ z innego katalogu albo biblioteki.
    if has_key(defined.variants, v) && not has_key(root.types, v) && not contains(v, ".")
      variants = put(variants, v, try_variant(all, v))
  return defined with variants: variants, dir: Named(name: project.src_dir + "/" + dir)

fn try_variant(all: Names, name: String) -> OwnVariant
  return get(all.variants, name) as OwnVariant or OwnVariant(public: true, owner: "")

fn repeated_names(project: Project, root: Names, known: Known) -> List<Diag>
  var out = []
  for f in project.files
    d = names.dir_of(f)
    if d != ""
      own = find_names(known, d) as Names or no_names()
      end = " jest już wprost w " + project.src_dir + "/, więc w katalogu " + d + " musi nazywać się inaczej"
      for p in item_places(f)
        if is_public(root, p.name)
          out = out + [Diag(file: f.path, line: p.line, message: p.name + end)]
      for p in term_places(f)
        if is_public(root, p.name) && has_key(own.variants, p.name)
          out = out + [Diag(file: f.path, line: p.line, message: "wariant " + p.name + end)]
  return out

fn item_places(file: SourceFile) -> List<DocMark>
  var out = []
  for item in file.items
    match item
      TypeDecl t => out = out + [DocMark(name: t.name, line: t.line)]
      FnDecl d => out = out + [DocMark(name: d.name, line: d.line)]
  return out

// Człony unii z pliku, razem z typami.
fn term_places(file: SourceFile) -> List<DocMark>
  var out = []
  for item in file.items
    match item
      TypeDecl t =>
        match t.body
          Rhs r =>
            for a in r.alts
              match a
                NamedType n => out = out + [DocMark(name: n.name, line: n.line)]
                UnionType => out = out
          RecordBody => out = out
      FnDecl => out = out
  return out

fn all_misused(known: Known, project: Project) -> List<Diag>
  var out = []
  for f in project.files + project.tests
    out = out + foreign_variants(known, f) + misused(known, f.path, file_nodes(f))
  for d in project.docs
    for b in d.blocks
      match b.steps
        DocBody s => out = out + misused(known, project.docs_dir + "/" + d.rel, steps_nodes(s.steps))
        DocError => out = out
  return sort_by(sort_by(out, d => d.line), d => d.file)

fn qualify_all(known: Known, project: Project) -> Project
  pass = Qualify(known: known)
  var docs = change_docs(pass, project.docs)
  return project with files: project.files.map(f => qualify(pass, known, f)), tests: project.tests.map(f => qualify(pass, known, f)), docs: docs

fn change_docs(pass: Pass, docs: List<DocFile>) -> List<DocFile>
  return docs.map(d => d with blocks: d.blocks.map(b => b with steps: change_doc(pass, b.steps)))

fn change_doc(pass: Pass, steps: DocSteps) -> DocSteps
  match steps
    DocBody b => return DocBody(steps: change_steps(pass, b.steps))
    DocError => return steps

fn qualify(pass: Pass, known: Known, file: SourceFile) -> SourceFile
  changed = change_file(pass, file)
  // W tests/ może być katalog, którego nie ma w src/, np. z samymi blokami `test`.
  match find_names(known, names.dir_of(file))
    Names own =>
      if own.dir is NoName
        return changed
      return change_file(Rename(place: names.dir_of(file), own: own), changed)
    NoKey => return changed

// Biblioteki z [libraries]. Kopie ich funkcji i typów dostają nazwy z kropką i trafiają do lib_files,
// więc następne etapy nie wiedzą, że to biblioteka.

type Libraries
  libs: List<Library>
  lib_files: List<SourceFile>
  known: Known
  builtin: Map<String, String>
  roots: Map<String, String>
  diags: List<Diag>
  next_id: Int

fn attach_libraries(read: Read, files: Files) -> Read | LoadError
  project = read.project
  var all = Libraries(libs: [], lib_files: [], known: nothing_known(), builtin: empty_map(), roots: empty_map(), diags: [], next_id: read.next_id)
  for e in section(project.toml, "libraries")
    all = add_library(all, project, e, files)
  if len(all.diags) > 0
    return NotLoaded(diags: all.diags)
  if len(all.known.list) == 0
    return read
  with_libs = project with libs: all.libs, lib_files: all.lib_files
  // Funkcja aplikacji o nazwie wbudowanej zasłania wbudowaną w całym programie, także w bibliotece.
  var diags = []
  for f in project.files
    for item in f.items
      match item
        FnDecl d =>
          match get(all.builtin, d.name)
            String lib =>
              diags = diags + [Diag(file: f.path, line: d.line, message: d.name + " zasłania funkcję wbudowaną, której używa biblioteka " + lib + "; zmień nazwę")]
            NoKey => _ = item
        TypeDecl => _ = item
  diags = by_place(diags + all_misused(all.known, with_libs))
  if len(diags) > 0
    return NotLoaded(diags: diags)
  return Read(project: qualify_all(all.known, with_libs), next_id: all.next_id, reals: true)

fn by_place(diags: List<Diag>) -> List<Diag>
  return sort_by(sort_by(diags, d => d.line), d => d.file)

fn add_library(all: Libraries, project: Project, entry: TomlEntry, files: Files) -> Libraries
  if has_key(all.known.places, entry.key)
    message = "[libraries] " + entry.key + " powtarza się; jeśli to inna biblioteka, napisz " + free_entry(project, entry)
    return all with diags: all.diags + [toml_diag(entry.line, message)]
  match read_library(project, entry, all.next_id, files)
    NotLoaded e => return all with diags: all.diags + e.diags, known: add_names(all.known, entry.key, no_names())
    LibraryRead r =>
      lib = r.library
      own = library_names(lib.proj)
      place = plain(under(project.root, lib.path))
      // Dwie nazwy jednej biblioteki to dwa różne typy tam, gdzie czytający widzi jeden.
      match get(all.roots, place)
        String first =>
          message = "[libraries] " + entry.key + ": to ta sama biblioteka co " + first + "; zostaw jeden wpis"
          return add_copies(all with diags: all.diags + [toml_diag(entry.line, message)], entry.key, r, own, place)
        NoKey => return add_copies(all, entry.key, r, own, place)

fn add_copies(all: Libraries, key: String, read: LibraryRead, own: Names, place: String) -> Libraries
  lib = read.library
  var copies = all.lib_files
  var builtin = all.builtin
  for f in lib.proj.files + lib.proj.lib_files
    copy = untested(f) with path: lib.path + "/" + f.path, is_lib: true, module: key + "." + f.module
    for n in file_nodes(copy)
      match n
        ExprNode e =>
          match e.expr.kind
            Call c =>
              known = has_key(own.fns, c.name) || type_public(own, c.name) is Bool || starts_with(c.name, rust_call())
              if not known && not has_key(builtin, c.name)
                builtin = put(builtin, c.name, key)
            _ => _ = n
        _ => _ = n
    copies = copies + [change_file(Rename(place: key, own: own), copy)]
  return all with libs: all.libs + [lib], lib_files: copies, known: add_names(all.known, key, own), builtin: builtin, roots: put(all.roots, place, key), next_id: read.next_id

fn library_names(project: Project) -> Names
  return names_of(project.files, ModuleFile(module: project.name), project.name)

// Bez przykładów i property: testy biblioteki uruchamia sowa test w jej katalogu.
fn untested(file: SourceFile) -> SourceFile
  return file with items: file.items.map(i => untested_item(i))

fn untested_item(item: Item) -> Item
  match item
    FnDecl d => return d with examples: [], properties: [], order: []
    TypeDecl => return item

// Ścieżka bez `.` i `..`.
fn plain(path: String) -> String
  var out = []
  for x in segments(path)
    if x == ".." && len(out) > 0 && at(out, len(out) - 1) != ".."
      out = but_last(out)
    else if x != "."
      out = out + [x]
  return join(out, "/")

// Jak biblioteka nazywa się u siebie: `name`, a bez niego klucz.
fn own_key(entry: TomlEntry) -> String
  return toml_text(entry.value, "name") as String or entry.key

// Czy nazwę ma w aplikacji coś poza wpisem `entry`: katalog w src/ albo inna biblioteka.
fn taken(project: Project, entry: TomlEntry, name: String) -> Bool
  others = section(project.toml, "libraries").filter(x => x.line != entry.line && (x.key == name || own_key(x) == name))
  return contains(project.dirs, name) || len(others) > 0

// Wpis z inną nazwą dla biblioteki, której nazwa jest zajęta: `sales_lib = { path = "../sales", name = "sales" }`.
fn free_entry(project: Project, entry: TomlEntry) -> String
  used = section(project.toml, "libraries").map(x => x.key)
  name = own_key(entry)
  var key = name + "_lib"
  var i = 2
  while contains(used, key)
    key = name + "_lib" + to_string(i)
    i = i + 1
  dir = library_dir(entry.value) as LibraryDir or LibraryDir(rust: false, path: "...")
  return key + " = { " + dir_text(dir) + ", name = " + names.quote(name) + " }"

type LibraryRead
  library: Library
  next_id: Int

fn library_error(entry: TomlEntry, message: String) -> LoadError
  return NotLoaded(diags: [toml_diag(entry.line, "[libraries] " + entry.key + ": " + message)])

// Katalog biblioteki z wpisu: `path = "…"`, a gdy jej kod jest w Ruście, `rust = "…"`.
type LibraryDir
  rust: Bool
  path: String

fn library_dir(value: TomlValue) -> LibraryDir | NoKey
  match toml_text(value, "path")
    String path => return LibraryDir(rust: false, path: path)
    NoKey => return LibraryDir(rust: true, path: try toml_text(value, "rust"))

fn dir_text(dir: LibraryDir) -> String
  if dir.rust
    return "rust = " + names.quote(dir.path)
  return "path = " + names.quote(dir.path)

// Katalog z wpisu, który nie ma innych pól niż name. Pusta ścieżka to zły wpis.
fn checked_dir(value: TomlValue) -> LibraryDir
  bad = LibraryDir(rust: false, path: "")
  match value
    TomlTable t =>
      dir = library_dir(value) as LibraryDir or return bad
      if len(t.fields) > 1 && (len(t.fields) > 2 || toml_text(value, "name") is NoKey)
        return bad
      var path = dir.path
      while without_end(path, "/") != path
        path = without_end(path, "/")
      return dir with path: path
    _ => return bad

fn read_library(project: Project, entry: TomlEntry, first_id: Int, files: Files) -> LibraryRead | LoadError
  dir = checked_dir(entry.value)
  path = dir.path
  if path == ""
    return library_error(entry, "podaj katalog biblioteki: " + entry.key + " = { path = \"../" + entry.key + "\" }")
  root = plain(under(project.root, path))
  if not is_project(root, files)
    return library_error(entry, "nie ma " + path + "/sowa.toml")
  match read_project(root, first_id, files)
    NotLoaded e => return NotLoaded(diags: e.diags.map(d => d with file: path + "/" + d.file))
    Read r =>
      full = with_rust(with_literals(r), r.next_id)
      lib = full.project
      message = not_library(lib)
      if message != ""
        return library_error(entry, path + " nie jest biblioteką: " + message)
      other = wrong_language(entry, dir, lib.rust is not NoRust)
      if other != ""
        return library_error(entry, other)
      wrong = wrong_name(project, entry, lib.name, dir)
      if wrong != ""
        return library_error(entry, wrong)
      return LibraryRead(library: Library(name: entry.key, path: path, proj: lib), next_id: full.next_id)

// Kod w Ruście ma być widać we wpisie, bo kompilator go nie sprawdza.
fn wrong_language(entry: TomlEntry, dir: LibraryDir, rust: Bool) -> String
  if dir.rust == rust
    return ""
  var name = ""
  match toml_text(entry.value, "name")
    String n => name = ", name = " + names.quote(n)
    NoKey => name = ""
  right = entry.key + " = { " + dir_text(dir with rust: rust) + name + " }"
  if rust
    return "kod tej biblioteki jest w Ruście, a to trzeba napisać: " + right
  return "biblioteka w " + dir.path + " nie ma rust/Cargo.toml, więc jest w Sowie; napisz " + right

fn wrong_name(project: Project, entry: TomlEntry, name: String, dir: LibraryDir) -> String
  start = "biblioteka w " + dir.path + " nazywa się " + name
  plain_entry = name + " = { " + dir_text(dir) + " }"
  if toml_text(entry.value, "name") is NoKey
    if name == entry.key
      return ""
    message = start + ", a w [libraries] musi mieć tę samą nazwę"
    if taken(project, entry, name)
      return message + "; " + name + " jest już zajęte, więc napisz " + entry.key + " = { " + dir_text(dir) + ", name = " + names.quote(name) + " }"
    return message
  if name != own_key(entry)
    return start + ", a nie " + own_key(entry)
  if name == entry.key
    return "name jest tu zbędne; napisz " + plain_entry
  // Bez tego ta sama biblioteka nazywałaby się w każdej aplikacji inaczej.
  if not taken(project, entry, name)
    return "inną nazwę daje się tylko przy konflikcie, a " + name + " jest wolne; napisz " + plain_entry
  if not good_name(entry.key)
    return "nazwa biblioteki " + names.quote(entry.key) + " musi składać się z małych liter a-z, cyfr i _, bo stoi w kodzie przed kropką"
  return ""

fn is_library(project: Project) -> Bool
  return not_library(project) == ""

// Dlaczego projekt nie jest biblioteką; pusty tekst, gdy jest.
fn not_library(project: Project) -> String
  if len(project.files.filter(f => has_main(f))) > 0
    return "ma funkcję main, więc to program"
  for s in ["resources", "resources.test"]
    if has_key(project.toml, s)
      return "ma [" + s + "], a biblioteka nie ma zasobów"
  if len(project.files.filter(f => is_main_file(project, f))) == 0
    return "nie ma " + project.src_dir + "/" + project.name + ".sowa z tym, co biblioteka udostępnia"
  return ""

fn has_main(file: SourceFile) -> Bool
  for item in file.items
    match item
      FnDecl d =>
        if d.name == "main"
          return true
      TypeDecl => _ = item
  return false

fn is_main_file(project: Project, file: SourceFile) -> Bool
  return not file.is_impl && file.module == project.name

fn library_rules(project: Project) -> List<Diag>
  var out = []
  if not good_name(project.name)
    out = out + [toml_diag(0, "nazwa biblioteki " + names.quote(project.name) + " musi składać się z małych liter a-z, cyfr i _, bo stoi w kodzie przed kropką")]
  own_libraries = section(project.toml, "libraries")
  if len(own_libraries) > 0
    out = out + [toml_diag(at(own_libraries, 0).line, "biblioteka nie może jeszcze używać innych bibliotek")]
  for f in project.files
    for item in f.items
      match item
        FnDecl d =>
          for p in d.params
            if is_cap_type(p.shape)
              message = "biblioteka nie może jeszcze brać uprawnień, a " + p.name + " ma typ " + names.type_text(p.shape)
              out = out + [Diag(file: f.path, line: p.line, message: message)]
        TypeDecl => _ = item
  out = out + rust_rules(project)
  // Aplikacja nie zapisze typu, którego nie widzi, więc nie może go dostać z publicznej funkcji.
  own = library_names(project)
  for f in project.files.filter(f => is_main_file(project, f))
    for n in file_nodes(untested(f))
      match n
        TypeNode t =>
          if type_public(own, t.name) == false
            message = t.name + " jest wewnętrzny, a używa go publiczna specyfikacja biblioteki; przenieś go do " + f.path
            out = out + [Diag(file: f.path, line: t.line, message: message)]
        _ => _ = n
  return out

fn is_cap_type(shape: TypeExpr) -> Bool
  match shape
    NamedType t => return names.is_cap(t.name)
    UnionType => return false

// `0.5` to Float, chyba że typ obok wymaga Money. `1` w miejscu na Float to Float, a w miejscu na Money kwota.
fn with_literals(read: Read) -> Project
  project = read.project
  all = project.files + project.tests
  bodies = doc_bodies(project.docs)
  if not read.reals && not has_decimal(all, bodies)
    return project
  // Bez plików w src/ i impl/ wzorzec nie sprawdza bloków z docs/.
  var checked = bodies
  if len(project.files) == 0
    checked = []
  found = checking.money_literals(names.build(project.files + project.lib_files), all, checked)
  pass = Literals(money: found.money, int_float: found.int_float, int_money: found.int_money)
  docs = change_docs(pass, project.docs)
  return project with files: project.files.map(f => change_file(pass, f)), tests: project.tests.map(f => change_file(pass, f)), docs: docs

fn doc_bodies(docs: List<DocFile>) -> List<List<Stmt>>
  var out = []
  for d in docs
    for b in d.blocks
      match b.steps
        DocBody s => out = out + [s.steps]
        DocError => out = out
  return out

fn has_decimal(files: List<SourceFile>, docs: List<List<Stmt>>) -> Bool
  for f in files
    if len(file_nodes(f).filter(n => is_decimal(n))) > 0
      return true
  for d in docs
    if len(steps_nodes(d).filter(n => is_decimal(n))) > 0
      return true
  return false

fn is_decimal(node: Node) -> Bool
  match node
    ExprNode e => return e.expr.kind is DecLit
    _ => return false
