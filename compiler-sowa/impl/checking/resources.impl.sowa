fn check_resources(s: State, project: load.Project) -> State
  no_main = "projekt nie ma funkcji main (a biblioteka to projekt bez main i bez zasobów, a to, co udostępnia,"
  match names.find_fn(s.env, "main")
    names.FnEntry f =>
      var out = check_main(s, project, f.decl, f.file.path)
      out = check_terminals(out, project, "resources")
      out = check_terminals(out, project, "resources.test")
      out = check_no_settings(out, project, "resources")
      out = check_no_settings(out, project, "resources.test")
      out = check_files(out, project, "resources", ".")
      out = check_files(out, project, "resources.test", "memory")
      out = check_servers(out, project, "resources")
      out = check_servers(out, project, "resources.test")
      out = check_plain(out, project, "resources")
      out = check_plain(out, project, "resources.test")
      out = check_only(out, project)
      return check_fakes(out, project)
    NoKey =>
      if load.is_library(project)
        return s with errors: s.errors + load.library_rules(project)
      return toml_err(s, 0, no_main + " stoi w " + project.src_dir + "/" + project.name + ".sowa)")

fn toml_err(s: State, line: Int, message: String) -> State
  return err_in(s, "sowa.toml", line, message)

fn check_main(s: State, project: load.Project, d: FnDecl, file: String) -> State
  given = resource_names(project, "resources")
  params = d.params.map(p => p.name)
  var out = s
  if params != given
    start = "parametry main (" + join(params, ", ") + ") muszą odpowiadać zasobom z [resources] w sowa.toml ("
    out = err_in(out, file, d.line, start + join(given, ", ") + ")")
  for p in d.params
    shape = names.type_text(p.shape)
    if cap_of(p.shape) == ""
      out = err_in(out, file, p.line, "main dostaje tylko uprawnienia, a " + p.name + " ma typ " + shape)
    else
      out = check_resource(out, project, "resources", p.name, cap_of(p.shape))
      out = check_resource(out, project, "resources.test", p.name, cap_of(p.shape))
  for e in distinct_keys(load.section(project.toml, "resources.test"))
    if not contains(given, e.key)
      out = toml_err(out, e.line, "[resources.test] " + e.key + ": nie ma go w [resources]")
  return out

// Każdy wpis z linią pierwszego o tej nazwie.
fn distinct_keys(entries: List<load.TomlEntry>) -> List<load.TomlEntry>
  return entries.map(e => at(entries.filter(x => x.key == e.key), 0))

fn check_resource(s: State, project: load.Project, part: String, name: String, shape: String) -> State
  found = load.section(project.toml, part).filter(e => e.key == name)
  if len(found) == 0
    return s
  e = at(found, 0)
  declared = kind_text(e)
  if declared == shape
    return s
  start = "[" + part + "] " + name + ": type = \"" + declared
  return toml_err(s, e.line, start + "\", a main ma " + name + ": " + shape)

// ---------- Terminal, Window, Speaker, Threads, Files i ExecutableFiles ----------

fn kind_text(e: load.TomlEntry) -> String
  return load.toml_text(e.value, "type") as String or ""

fn of_type(project: load.Project, part: String, shape: String) -> List<load.TomlEntry>
  return load.section(project.toml, part).filter(e => kind_text(e) == shape)

fn fields_in(e: load.TomlEntry) -> List<load.TomlField>
  match e.value
    load.TomlTable t => return t.fields
    _ => return []

// args i input zastępują wiersz poleceń i wejście programu, więc mają sens tylko w testach.
fn check_terminals(s: State, project: load.Project, part: String) -> State
  var out = s
  for e in of_type(project, part, "Terminal")
    for f in fields_in(e)
      problem = terminal_problem(part, f)
      if problem != ""
        out = toml_err(out, e.line, "[" + part + "] " + e.key + ": " + f.name + " " + problem)
  return out

fn check_no_settings(s: State, project: load.Project, part: String) -> State
  var out = s
  for e in load.section(project.toml, part)
    shape = kind_text(e)
    if contains(["Window", "Speaker", "Threads"], shape)
      for f in fields_in(e)
        if not contains(["type", "only"], f.name)
          start = "[" + part + "] " + e.key + ": " + f.name
          out = toml_err(out, e.line, start + " nie jest polem " + shape + " (jest tylko only)")
  return out

fn terminal_problem(part: String, f: load.TomlField) -> String
  only_tests = "działa tylko w [resources.test]; program "
  match f.name
    "type" => return ""
    "only" => return ""
    "args" =>
      if part == "resources"
        return only_tests + "dostaje argumenty z wiersza poleceń: sowa run -- ARGUMENTY"
      if is_text_list(f.value)
        return ""
      return "musi być listą tekstów, np. [\"dane.txt\", \"5\"]"
    "input" =>
      if part == "resources"
        return only_tests + "czyta standardowe wejście"
      if f.value is load.TomlText
        return ""
      return "musi być tekstem, np. \"raz\\ndwa\""
    _ => return "nie jest polem Terminal (są args, input i only)"

fn is_text_list(value: load.TomlValue) -> Bool
  match value
    load.TomlList l => return len(l.items.filter(x => x is not load.TomlText)) == 0
    _ => return false

// Files i ExecutableFiles potrzebują katalogu z plikami, także w testach.
fn check_files(s: State, project: load.Project, part: String, sample: String) -> State
  var out = s
  for e in load.section(project.toml, part)
    if contains(["Files", "ExecutableFiles"], kind_text(e))
      problems = fields_in(e).map(f => file_field_problem(project, kind_text(e), f, sample)) + [dir_problem(e, sample)]
      for problem in problems
        if problem != ""
          out = toml_err(out, e.line, "[" + part + "] " + e.key + ": " + problem)
  return out

fn file_field_problem(project: load.Project, shape: String, f: load.TomlField, sample: String) -> String
  if contains(["type", "only"], f.name)
    return ""
  if f.name == "dir"
    if f.value is load.TomlText
      return ""
    return "dir musi być tekstem, np. dir = \"" + sample + "\""
  if shape == "ExecutableFiles"
    return f.name + " nie jest polem ExecutableFiles (są dir i only)"
  if f.name != "static"
    return f.name + " nie jest polem Files (są dir, static i only)"
  if f.value is not load.TomlText
    return "static musi być katalogiem z plikami, np. \"" + project.impl_dir + "/public\""
  problem = not_public(project, text_in(f.value))
  if problem == ""
    return ""
  return "static " + problem

fn dir_problem(e: load.TomlEntry, sample: String) -> String
  has_dir = load.toml_field(e.value, "dir") is not NoKey
  has_static = kind_text(e) == "Files" && load.toml_field(e.value, "static") is not NoKey
  if has_dir && has_static
    return "dir i static się wykluczają: static to katalog wbudowany w program, tylko do odczytu"
  if has_dir || has_static
    return ""
  return "brakuje dir, czyli katalogu z plikami, np. dir = \"" + sample + "\""

// ---------- Server ----------

// Literówka w nazwie pola nie może po cichu wyłączyć plików strony ani CORS.
fn check_servers(s: State, project: load.Project, part: String) -> State
  var out = s
  for e in of_type(project, part, "Server")
    for f in fields_in(e)
      problem = server_problem(project, f)
      if problem != ""
        out = toml_err(out, e.line, "[" + part + "] " + e.key + ": " + f.name + " " + problem)
  return out

fn server_problem(project: load.Project, f: load.TomlField) -> String
  value = text_in(f.value)
  match f.name
    "type" => return ""
    "only" => return ""
    "listen" =>
      if is_listen(value)
        return ""
      return "musi być adresem z portem, np. \"127.0.0.1:7777\""
    "cors" =>
      if value == "*" || is_origin(value)
        return ""
      return "musi być adresem strony bez ścieżki, np. \"https://app.example\", albo \"*\", czyli każdą stroną"
    "static" =>
      if f.value is load.TomlText
        return not_public(project, value)
      return "musi być katalogiem z plikami strony, np. \"" + project.impl_dir + "/public\""
    _ => return "nie jest polem Server (są listen, cors, static i only)"

fn text_in(value: load.TomlValue) -> String
  match value
    load.TomlText t => return t.text
    _ => return ""

fn is_listen(address: String) -> Bool
  parts = split(address, ":")
  port = drop_prefix(at(parts, len(parts) - 1), "+")
  host_length = len(address) - len(at(parts, len(parts) - 1)) - 1
  number = parse_int(port) as Int or return false
  return host_length > 0 && all_in(port, "0123456789") && number <= 65535

fn is_origin(address: String) -> Bool
  if starts_with(address, "https://")
    return is_host(drop_prefix(address, "https://"))
  return starts_with(address, "http://") && is_host(drop_prefix(address, "http://"))

fn is_host(text: String) -> Bool
  return text != "" && all_in(text, "abcdefghijklmnopqrstuvwxyz0123456789.-:[]")

fn all_in(text: String, allowed: String) -> Bool
  return len(chars(text).filter(c => not contains(allowed, c))) == 0

// Dlaczego katalog nie może być w `static`. Serwer pokazuje go całemu światu, a Files wbudowuje w program, więc
// musi leżeć w impl/, obok kodu, a nie obok bazy i sekretów. Dowiązanie też odpada: zmieniłoby zawartość
// bez zmiany w sowa.toml.
fn not_public(project: load.Project, dir: String) -> String
  home = project.impl_dir + "/"
  segments = split(drop_prefix(dir, home), "/")
  if not starts_with(dir, home) || len(segments.filter(x => x == "" || x == "." || x == "..")) > 0
    start = "musi być katalogiem w " + home + ", np. \"" + home + "public\""
    return start + ": wszystko, co w nim leży, widzi każdy"
  var path = project.impl_dir
  for x in segments
    path = path + "/" + x
    match get(project.kinds, path) as load.PathKind or load.IsNothing
      load.IsDir => _ = x
      load.IsLink => return "nie może prowadzić przez dowiązanie symboliczne"
      load.IsFile => return "musi być katalogiem, a jest plikiem"
      load.IsNothing => return "wskazuje katalog, którego nie ma: " + dir
  return ""

// ---------- pozostałe typy ----------

// Literówka nie może po cichu wyłączyć only ani nazwy zmiennej z tokenem.
fn check_plain(s: State, project: load.Project, part: String) -> State
  var out = s
  for e in load.section(project.toml, part)
    have = plain_fields(kind_text(e))
    for f in fields_in(e)
      if len(have) > 0 && not contains(["type", "only"] + have, f.name)
        start = "[" + part + "] " + e.key + ": " + f.name + " nie jest polem " + kind_text(e)
        out = toml_err(out, e.line, start + " (są " + join(have, ", ") + " i only)")
  return out

// Pola zasobów, które nie mają własnych reguł, poza type i only.
fn plain_fields(kind: String) -> List<String>
  match kind
    "Db" => return ["url"]
    "DbRead" => return ["url"]
    "Http" => return ["url", "token_env", "fake"]
    "Mailer" => return ["server", "from", "login_env"]
    "Clock" => return ["now"]
    "Random" => return ["seed", "seed_env"]
    _ => return []

// ---------- atrapy HTTP ----------

// Atrapa to czysta funkcja (HttpRequest) -> HttpResponse, pod opieką CODEOWNERS.
fn check_fakes(s: State, project: load.Project) -> State
  var out = s
  for e in load.section(project.toml, "resources.test")
    match load.toml_text(e.value, "fake")
      String fake => out = check_fake(out, project, fake, e.line)
      NoKey => out = out
  return out

fn check_fake(s: State, project: load.Project, fake: String, line: Int) -> State
  f = names.find_fn(s.env, fake) as names.FnEntry or return toml_err(s, line, "atrapa " + fake + " nie istnieje")
  var out = s
  if not answers_http(f.decl)
    start = "atrapa " + fake + " musi mieć sygnaturę fn "
    out = toml_err(out, line, start + fake + "(req: HttpRequest) -> HttpResponse")
  imp = f.imp as names.FnSource or return out
  path = imp.file.path
  if len(project.codeowners.filter(r => glob_match(r.pattern, path))) == 0
    start = "ciało atrapy " + fake + " musi mieć właściciela w CODEOWNERS"
    out = err_in(out, path, 0, start + ": człowiek czyta atrapy")
  shown = project.gitattributes.filter(r => contains(r.words, "-linguist-generated") && glob_match(r.pattern, path))
  if len(shown) == 0
    start = path + " musi mieć -linguist-generated w .gitattributes"
    out = err_in(out, path, 0, start + ", żeby był widoczny w diffie")
  return out

fn answers_http(d: FnDecl) -> Bool
  result = d.result as TypeExpr or return false
  if len(d.params) != 1 || names.type_text(result) != "HttpResponse"
    return false
  return names.type_text(at(d.params, 0).shape) == "HttpRequest"

fn glob_match(pattern: String, path: String) -> Bool
  p = without_slashes(pattern)
  whole = glob(chars(p), chars(path), 0, 0)
  if contains(p, "/")
    return whole || last_part(p) == "" && starts_with(path, p)
  return whole || glob(chars(p), chars(last_part(path)), 0, 0)

fn last_part(path: String) -> String
  parts = split(path, "/")
  return at(parts, len(parts) - 1)

fn without_slashes(pattern: String) -> String
  if starts_with(pattern, "/")
    return without_slashes(drop_prefix(pattern, "/"))
  return pattern

// Czy wzorzec p od miejsca i pasuje do s od miejsca k.
fn glob(p: List<String>, s: List<String>, i: Int, k: Int) -> Bool
  if i >= len(p)
    return k == len(s)
  if at(p, i) != "*"
    return k < len(s) && at(s, k) == at(p, i) && glob(p, s, i + 1, k + 1)
  across = i + 1 < len(p) && at(p, i + 1) == "*"
  if across && glob(p, s, i + 2, k) || not across && glob(p, s, i + 1, k)
    return true
  return k < len(s) && (across || at(s, k) != "/") && glob(p, s, i, k + 1)
