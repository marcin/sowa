// Powiązanie opisu (sekcji .md albo całego pliku) z symbolem. via to `doc` i `why` przy definicji albo `{}`,
// czyli odnośnik {Symbol} w tekście.
type Link
  target: String
  symbol: String
  via: String

type Row
  link: Link
  hash: String
  line: Int

// Hash symbolu i to, co się zmieniło, gdy hash jest inny.
type Mark
  hash: String
  what: String

// Opis, którego nie ma przejrzanego. changed to symbole z powodem, a fresh to nowe powiązania.
type Pending
  target: String
  symbols: List<String>
  changed: List<String>
  fresh: List<String>
  line: Int

fn warnings(project: load.Project, env: names.Env, files: Files) -> List<Diag>
  match files.read(load.under(project.root, "docs.lock"))
    String text => return pending(project, env, rows(text)).map(p => warning(project.docs_dir, p))
    _ => return []

fn warning(docs_dir: String, p: Pending) -> Diag
  start = docs_dir + "/" + p.target + " nie był "
  changed = "przeglądany od zmiany " + join(p.changed, ", ")
  fresh = "powiązania: " + join(p.fresh, ", ")
  var message = start + changed + "; nowe " + fresh
  if len(p.changed) == 0
    message = start + "jeszcze przeglądany (" + fresh + ")"
  else if len(p.fresh) == 0
    message = start + changed
  return Diag(file: "docs.lock", line: p.line, message: message)

// Wiersze: opis, symbol, przez, hash, kto, kiedy.
fn rows(text: String) -> List<Row>
  var out = []
  var line = 0
  for raw in load.lines_of(text)
    line = line + 1
    words = load.words(raw)
    if len(words) >= 6 && not starts_with(at(words, 0), "#")
      link = Link(target: at(words, 0), symbol: at(words, 1), via: at(words, 2))
      out = out + [Row(link: link, hash: at(words, 3), line: line)]
  return out

// Powiązania jednego opisu stoją obok siebie, bo są posortowane.
fn pending(project: load.Project, env: names.Env, lock: List<Row>) -> List<Pending>
  var out = []
  var last = Pending(target: "", symbols: [], changed: [], fresh: [], line: 0)
  for link in links(project)
    mark = symbol_mark(project, env, link.symbol)
    known = lock.filter(r => r.link == link)
    if len(known) == 0 || at(known, 0).hash != mark.hash
      if link.target != last.target
        out = with_pending(out, last)
        last = Pending(target: link.target, symbols: [], changed: [], fresh: [], line: 0)
      if last.line == 0 && len(known) > 0
        last = last with line: at(known, 0).line
      if not contains(last.symbols, link.symbol)
        last = last with symbols: last.symbols + [link.symbol]
        if len(known) == 0
          last = last with fresh: last.fresh + [link.symbol]
        else
          last = last with changed: last.changed + [link.symbol + " (" + mark.what + ")"]
  return with_pending(out, last)

fn with_pending(found: List<Pending>, p: Pending) -> List<Pending>
  if p.target == ""
    return found
  return found + [p]

fn links(project: load.Project) -> List<Link>
  var out = []
  for f in project.files
    if not f.is_impl
      out = out + own_links(f.header, f.path)
      for item in f.items
        match item
          TypeDecl t => out = out + own_links(t.directives, t.name)
          FnDecl d => out = out + own_links(d.directives, d.name)
  for d in project.docs
    out = out + d.refs.map(r => Link(target: section_of(d, r.line), symbol: r.name, via: "{}"))
  return distinct(sort_by(sort_by(sort_by(out, x => x.via), x => x.symbol), x => x.target))

fn own_links(directives: List<Directive>, symbol: String) -> List<Link>
  found = directives.filter(d => d.kind == "doc" || d.kind == "why")
  return found.map(d => Link(target: trim(d.text), symbol: symbol, via: d.kind))

// Najbliższy nagłówek nad linią, a przed pierwszym nagłówkiem cały plik.
fn section_of(doc: load.DocFile, line: Int) -> String
  above = doc.headings.filter(h => h.line <= line)
  if len(above) == 0
    return doc.rel
  return doc.rel + "#" + at(above, len(above) - 1).name

fn symbol_mark(project: load.Project, env: names.Env, name: String) -> Mark
  for f in project.files
    if not f.is_impl && f.path == name
      return Mark(hash: fnv(join(f.items.map(i => item_text(i)), "\n")), what: "zmieniły się definicje w pliku")
  match names.find_fn(env, name)
    names.FnEntry f => return Mark(hash: fnv(names.signature(f.decl)), what: "zmieniła się sygnatura")
    NoKey => _ = name
  match names.find_type(env, name)
    names.TypeEntry t => return type_mark(type_text(t.decl))
    NoKey => _ = name
  for t in env.type_list
    if has_variant(t.decl.body, name)
      return type_mark(type_text(t.decl))
  for union in ["Method", "MailError", "FileError"]
    match names.builtin_union(union)
      List variants =>
        if contains(variants, name)
          return type_mark(union + " = " + join(variants, " | "))
      NoKey => _ = union
  return Mark(hash: fnv(name), what: "zmienił się symbol")

fn type_mark(text: String) -> Mark
  return Mark(hash: fnv(text), what: "zmienił się typ")

fn has_variant(body: TypeBody, name: String) -> Bool
  match body
    Rhs r => return contains(r.alts.map(a => plain_name(a)), name)
    RecordBody => return false

fn plain_name(shape: TypeExpr) -> String
  match shape
    NamedType t => return t.name
    UnionType => return ""

fn item_text(item: Item) -> String
  match item
    TypeDecl t => return type_text(t)
    FnDecl d => return names.signature(d)

fn type_text(t: TypeDecl) -> String
  match t.body
    Rhs r => return "type " + t.name + " = " + join(r.alts.map(a => names.type_text(a)), " | ")
    RecordBody r =>
      return "type " + t.name + "\n" + join(r.fields.map(f => "  " + f.name + ": " + names.type_text(f.shape)), "\n")

// Pierwsze 6 cyfr FNV-1a z 64 bitów. Liczba 64-bitowa to dwie połówki, a mnoży się ją przez 2^40 + 435.
fn fnv(text: String) -> String
  example fnv("") == "cbf29c"
  example fnv("a") == "af63dc"
  example fnv("foobar") == "859441"

  half = 4294967296
  var high = 3421674724
  var low = 2216829733
  data = to_bytes(text)
  var i = 0
  while i < len(data)
    x = bit_xor(low, at(data, i))
    product = x * 435
    low = product % half
    high = (high * 435 + product / half + x * 256) % half
    i = i + 1
  return to_hex(bytes([high / 16777216, high / 65536 % 256, high / 256 % 256]))
