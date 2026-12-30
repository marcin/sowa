// program.rs:66 (lower)
fn lower_program(p: load.Project, env: names.Env, resources: List<String>, fakes: List<String>, embed: Bool, helpers: List<String>, files: Files) -> Lowered | CannotLower
  begin = program(env, helpers)
  c = begin.ctx
  if not has_key(c.sig_ids, "main")
    return CannotLower(text: "program nie ma funkcji main")
  m = entry(c, begin.state, "main", len(resources))
  main_id = m.value
  r = resource_specs(c, m.state, p, fakes, embed, files)
  if r.error != ""
    return CannotLower(text: r.error)
  specs = r.value
  d = defs(c, r.state)
  types = d.value
  s = run_jobs(c, d.state)
  if s.odd != ""
    return CannotLower(text: s.odd)
  h = head(s, types, main_id, resources, specs)
  words = h.value
  at_ = put_desc(h.state, words)
  start_at = at_.value
  g = at_.state
  // Położenie nagłówka zajmuje pierwsze cztery bajty danych.
  data = le_word(start_at) + g.data.b
  return Lowered(program: Program(funcs: all_funcs(g), data: data, ones: len(g.ones), places: g.data.fns), helps: c.helps)

fn run_jobs(c: Ctx, s: Low) -> Low
  var g = s
  while g.todo_count > 0 && g.odd == ""
    n = get(g.todo, g.todo_count - 1) as Int or 0
    j = at(g.jobs, n)
    g = run_job(c, (g with todo_count: g.todo_count - 1), j)
  return g

// Numery bez funkcji zostają puste.
fn all_funcs(s: Low) -> List<MaybeFunc>
  var out = []
  var id = 0
  while id < s.func_count
    match get(s.func_at, id)
      Int i => out = out + [at(s.func_list, i)]
      NoKey => out = out + [NoFunc]
    id = id + 1
  return out

// Nagłówek danych: typy wartości, typy sprawdzane w runtime, typy programu, main i zasoby.
fn head(s: Low, types: Desc, main_id: Int, resources: List<String>, specs: Desc) -> MadeDesc
  var d = add_words(new_desc(), [s.rep_count])
  var i = 0
  while i < s.rep_count
    d = join_desc(d, rep_desc(s, i))
    i = i + 1
  d = add_words(d, [s.type_count])
  var g = s
  i = 0
  while i < s.type_count
    m = put_desc(g, type_desc(g, i))
    offset = m.value
    g = m.state
    d = add_words(d, [offset])
    i = i + 1
  d = add_words(desc_fn(join_desc(d, types), main_id), [len(resources)])
  m = desc_texts(g, d, resources)
  out = m.value
  return MadeDesc(state: m.state, value: join_desc(out, specs))

// program.rs:143
fn want(c: Ctx, s: Low, name: String, any: Bool) -> Low
  id = fn_id(c, name, any)
  if has_key(s.asked, id)
    return s
  var j = FunJob(name: name) as Job
  if any
    j = AnyJob(name: name)
  n = len(s.jobs)
  return s with asked: put(s.asked, id, true), jobs: s.jobs + [j], todo: put(s.todo, s.todo_count, n), todo_count: s.todo_count + 1

fn fn_id(c: Ctx, name: String, any: Bool) -> Int
  match sig_of(c, name)
    NoSig => return -1
    Sig x =>
      if any
        return x.any
      return x.id

// program.rs:152
fn entry(c: Ctx, s: Low, name: String, given: Int) -> MadeInt
  id = s.func_count
  m = fix(c, (s with func_count: id + 1), EntryJob(name: name, given: given))
  return MadeInt(state: keep_gen(m.state, id), value: id)

fn entry_body(c: Ctx, s: Low, name: String, given: Int) -> Low
  match sig_of(c, name)
    NoSig => return bug(s, "nie ma funkcji " + name)
    Sig x =>
      var g = add_param(new_int(s), 0)
      g = add_param(new_int(g), 1)
      g = add_param(new_int(g), 2)
      n = len(x.params)
      var all = []
      while len(all) < given
        m = owned(c, g, KDyn, AtMemory(at: RegAt(reg: 1, offset: 32 * len(all))))
        v = m.value
        g = m.state
        all = all + [v]
      var vs = []
      for v in all
        if len(vs) < n
          vs = vs + [v]
        else
          g = done(g, v)
      while len(vs) < n
        vs = vs + [unit_val()]
      m = call_sig(c, want(c, g, name, true), x.any, x.ret, x.params.map(_k => KDyn), x.params.map(_k => false), vs)
      back = m.value
      d = to_dyn(c, m.state, back)
      y = d.value
      o = own(c, d.state, y)
      from = o.value
      return ret(store(o.state, from, KDyn, RegAt(reg: 2, offset: 0)), NoReg)

// program.rs:182
fn defs(c: Ctx, s: Low) -> MadeDesc
  var g = s
  var n = 0
  var all = new_desc()
  for t in c.env.type_list
    m = fix(c, (g with file: t.file.path), TypeJob(name: t.decl.name, body: t.decl.body))
    out = m.value
    g = m.state
    n = n + len(out)
    for d in out
      all = join_desc(all, d)
  return MadeDesc(state: g, value: join_desc(add_words(new_desc(), [n]), all))

// program.rs:202
fn def(c: Ctx, s: Low, name: String, body: TypeBody) -> MadeDescs
  match body
    RecordBody r =>
      t = desc_text(s, add_words(new_desc(), [0]), name)
      d = t.value
      m = def_fields(c, t.state, r.fields, d)
      out = m.value
      return MadeDescs(state: m.state, value: [out])
    Rhs r => return def_alts(c, s, name, r.alts)

fn def_alts(c: Ctx, s: Low, name: String, shapes: List<TypeExpr>) -> MadeDescs
  var g = s
  var out = []
  var parts = []
  for t in shapes
    match t
      UnionType => _ = name
      NamedType x =>
        if names.is_type(c.env, x.name)
          m = ty_desc(c, g, t, [], new_desc())
          a = m.value
          g = m.state
          parts = parts + [a]
        else
          m = def_variant(c, g, x.name, x.fields)
          d = m.value
          g = m.state
          out = out + [d]
          w = desc_text(g, add_words(new_desc(), [6]), x.name)
          a = w.value
          g = w.state
          parts = parts + [a]
  m = desc_text(g, add_words(new_desc(), [3]), name)
  var all = m.value
  if len(parts) != 1
    all = add_words(all, [7, len(parts)])
  for a in parts
    all = join_desc(all, a)
  return MadeDescs(state: m.state, value: out + [all])

fn def_variant(c: Ctx, s: Low, name: String, fs: MaybeFields) -> MadeDesc
  match fs
    NoFields => return desc_text(s, add_words(new_desc(), [1]), name)
    Fields f =>
      t = desc_text(s, add_words(new_desc(), [2]), name)
      d = t.value
      return def_fields(c, t.state, f.list, d)

// program.rs:242
fn def_fields(c: Ctx, s: Low, fs: List<Field>, d: Desc) -> MadeDesc
  var g = s
  var out = add_words(d, [len(fs)])
  for f in fs
    t = desc_text(g, out, f.name)
    out = t.value
    m = ty_desc(c, t.state, f.shape, [], out)
    out = m.value
    g = m.state
  return MadeDesc(state: g, value: out)

fn resource_specs(c: Ctx, s: Low, p: load.Project, fakes: List<String>, embed: Bool, files: Files) -> MadeSpec
  test = load.section(p.toml, "resources.test")
  entries = load.section(p.toml, "resources")
  var out = MadeSpec(state: s, value: add_words(new_desc(), [len(entries)]), error: "")
  for e in entries
    var used = e
    if contains(fakes, e.key)
      for t in test
        if t.key == e.key
          used = t
    d = out.value
    if out.error == ""
      out = spec(c, out.state, p, used, embed, files, d)
  return out

// Zasób z sowa.toml. Dopisuje jego opis do d.
// program.rs:251
fn spec(c: Ctx, s: Low, p: load.Project, e: load.TomlEntry, embed: Bool, files: Files, d: Desc) -> MadeSpec
  m = desc_texts(s, d, [e.key, load.toml_text(e.value, "type") as String or ""])
  var out = m.value
  var g = m.state
  for k in ["url", "now", "seed", "seed_env", "listen", "token_env", "server", "from", "login_env", "dir", "input", "cors"]
    o = desc_opt(g, out, option(e.value, k))
    out = o.value
    g = o.state
  f = load.toml_text(e.value, "fake") as String or ""
  if f != "" && has_key(c.sig_ids, f)
    n = entry(c, g, f, 1)
    out = desc_fn(out, n.value)
    g = n.state
  else
    out = add_words(out, [0])
  match load.toml_field(e.value, "args")
    load.TomlList l =>
      texts = arg_texts(l.items)
      a = desc_texts(g, add_words(out, [1, len(texts)]), texts)
      out = a.value
      g = a.state
    _ => out = add_words(out, [0])
  match load.toml_text(e.value, "static")
    NoKey => return MadeSpec(state: g, value: add_words(out, [0]), error: "")
    String dir =>
      if embed
        return static_files(g, p.root + "/" + dir, files, out)
      t = desc_text(g, add_words(out, [1]), dir)
      d2 = t.value
      return MadeSpec(state: t.state, value: d2, error: "")

fn option(value: load.TomlValue, name: String) -> facts.MaybeText
  match load.toml_field(value, name)
    load.TomlText t => return t.text
    load.TomlInt n =>
      if name == "seed"
        return to_string(n.value)
      return facts.NoText
    _ => return facts.NoText

fn arg_texts(items: List<load.TomlValue>) -> List<String>
  var out = []
  for x in items
    match x
      load.TomlText t => out = out + [t.text]
      _ => _ = x
  return out

// Pliki strony razem z zawartością. Katalogu, którego nie da się przeczytać, nie zgłasza, tak jak Rust.
fn static_files(s: Low, dir: String, files: Files, d: Desc) -> MadeSpec
  list = facts.public_files(dir, files) as List<facts.PublicFile> or []
  var out = add_words(d, [2, len(list)])
  var g = s
  for f in list
    match files.read_bytes(f.path)
      Bytes b =>
        n = desc_text(g, out, f.name)
        out = n.value
        w = desc_bytes(n.state, out, b)
        out = w.value
        g = w.state
      _ => return MadeSpec(state: g, value: out, error: f.path + ": nie da się przeczytać")
  return MadeSpec(state: g, value: out, error: "")
