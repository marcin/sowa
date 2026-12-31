// Zakończenie z komunikatem na stderr. Kod 2 to złe wywołanie, a 1 to każdy inny błąd.
type Failure
  code: Int
  message: String

fn main(terminal: Terminal, files: Files, templates: Files, output: ExecutableFiles)
  words = terminal.args()
  if len(words) > 0 && at(words, 0) == "dump"
    dump.run(terminal, files, templates, output, but_first(words))
    return
  match run(terminal, files, templates, output, words)
    String done => terminal.write(done + "\n")
    Failure f =>
      terminal.write_error(f.message + "\n")
      terminal.exit(f.code)

fn run(terminal: Terminal, files: Files, templates: Files, output: ExecutableFiles, words: List<String>) -> String | Failure
  if len(words) == 0
    return Failure(code: 2, message: usage())
  command = at(words, 0)
  dir = try project_dir(but_first(words))
  if contains(["help", "--help", "-h"], command)
    return usage()
  if not contains(["check", "build"], command)
    return Failure(code: 2, message: "nieznane polecenie " + command + "\n\n" + usage())
  project = try read_project(dir, files)
  if command == "build" && load.is_library(project)
    message = ": to biblioteka, więc nie ma programu do uruchomienia; sprawdzają ją sowa check i sowa test"
    return Failure(code: 1, message: project.name + message)
  env = names.build(project.files + project.lib_files)
  terminal.write_error(try warnings(project, env, files, command == "check"))
  if command == "build"
    match load.rust_library(project)
      String name =>
        message = ": biblioteka " + name + " jest w Ruście, a ten kompilator jej nie dołączy; użyj sowa build z kompilatora w Ruście"
        return Failure(code: 1, message: project.name + message)
      NoKey => _ = command
    return try build(project, env, files, templates, output)
  terminal.write_error(diag_lines("uwaga", skipped_proofs(project)))
  code = len(project.files.filter(f => f.is_impl))
  specs = plural(len(project.files) - code + len(project.tests), "plik", "pliki", "plików")
  sources = specs + " .sowa, " + plural(code, "plik", "pliki", "plików") + " .sw, "
  docs = plural(len(project.docs), "plik", "pliki", "plików")
  return project.name + ": w porządku (" + sources + docs + " w docs/)"

fn but_first(words: List<String>) -> List<String>
  var rest = []
  var i = 1
  while i < len(words)
    rest = rest + [at(words, i)]
    i = i + 1
  return rest

fn project_dir(words: List<String>) -> String | Failure
  var dir = ""
  for w in words.filter(w => w != "--native")
    if starts_with(w, "-")
      return Failure(code: 2, message: "nieznana opcja " + w + "\n\n" + usage())
    if dir != ""
      hint = " (katalog projektu jest już podany; argumenty programu stoją po --: sowa run KATALOG -- " + w + ")"
      return Failure(code: 2, message: "nieoczekiwany argument " + w + hint)
    dir = w
  if dir == ""
    return "."
  return dir

fn read_project(dir: String, files: Files) -> load.Project | Failure
  match load.find_root(dir, files)
    NoKey => return Failure(code: 1, message: no_project(dir))
    String root =>
      match load.load(root, files)
        load.Project p => return p
        load.NotLoaded e => return Failure(code: 1, message: trim(diag_lines("błąd", e.diags)))

// Files widzi tylko bieżący katalog, więc przy innej ścieżce sowa.toml może być, tylko nie dla tego kompilatora.
fn no_project(dir: String) -> String
  example no_project("examples/nic") == "nie ma sowa.toml w examples/nic ani wyżej"
  example contains(no_project("../inny"), "ścieżkę względną")

  if starts_with(dir, "/") || contains(split(dir, "/"), "..")
    return "nie mogę wczytać " + dir + ": widzę tylko bieżący katalog i to, co jest pod nim, więc podaj stąd ścieżkę względną"
  return "nie ma sowa.toml w " + dir + " ani wyżej"

// Tekst z uwagami albo, gdy są błędy, uwagi i błędy razem.
fn warnings(project: load.Project, env: names.Env, files: Files, tests: Bool) -> String | Failure
  match checking.problems(project, env, docslock.warnings(project, env, files), tests)
    checking.BrokenLibraries broken =>
      count = plural(len(broken.errors), "błąd", "błędy", "błędów")
      return Failure(code: 1, message: diag_lines("błąd", broken.errors) + project.name + ": " + count + " w bibliotekach")
    checking.Checked done =>
      text = diag_lines("uwaga", done.warnings)
      if len(done.errors) == 0
        return text
      count = plural(len(done.errors), "błąd", "błędy", "błędów")
      return Failure(code: 1, message: text + diag_lines("błąd", done.errors) + project.name + ": " + count)

// Dowodów (prove.rs) ten kompilator jeszcze nie umie, więc mówi, których linii nie sprawdził.
fn skipped_proofs(project: load.Project) -> List<Diag>
  var out = []
  for f in project.files
    for item in f.items
      match item
        FnDecl d =>
          found = d.properties.filter(p => p.proof)
          message = "proof niesprawdzony: dowody umie na razie tylko sowa check z kompilatora w Ruście"
          out = out + found.map(p => Diag(file: f.path, line: p.line, message: message))
        TypeDecl => _ = item
  return out

fn build(project: load.Project, env: names.Env, files: Files, templates: Files, output: ExecutableFiles) -> String | Failure
  path = load.under(project.root, ".sowa/app")
  match builder.program_file(project, env, [], "app", files, templates)
    builder.BuildError e => return Failure(code: 1, message: project.name + ": " + e.message)
    Bytes program =>
      match output.write(path, program)
        FileSaved => return project.name + ": zapisano " + path
        FileError => return Failure(code: 1, message: project.name + ": nie można zapisać " + path)

fn diag_lines(kind: String, found: List<Diag>) -> String
  return join(found.map(d => kind + ": " + names.diag_text(d) + "\n"), "")

fn plural(n: Int, one: String, few: String, many: String) -> String
  example plural(1, "plik", "pliki", "plików") == "1 plik"
  example plural(22, "plik", "pliki", "plików") == "22 pliki"
  example plural(12, "plik", "pliki", "plików") == "12 plików"

  if n == 1
    return "1 " + one
  if n % 10 >= 2 && n % 10 <= 4 && not (n % 100 >= 12 && n % 100 <= 14)
    return to_string(n) + " " + few
  return to_string(n) + " " + many

fn usage() -> String
  return join([
    "użycie: sowa <polecenie> [KATALOG]",
    "",
    "polecenia:",
    "  check    sprawdza projekt: typy, sygnatury, uprawnienia i dokumentację; dowodów (proof) jeszcze nie sprawdza",
    "  build    sprawdza i kompiluje program do .sowa/app, na razie tylko na macOS na Apple Silicon",
    "  help     pokazuje tę pomoc",
    "",
    "To kompilator Sowy napisany w Sowie. Pozostałe polecenia (run, test, ask, review) i opcje ma na razie",
    "tylko kompilator w Ruście. --native jest przyjmowane i niczego nie zmienia.",
    "",
    "KATALOG to katalog projektu albo dowolny katalog pod nim (domyślnie bieżący). Kompilator widzi tylko",
    "bieżący katalog i to, co jest pod nim.",
  ], "\n")
