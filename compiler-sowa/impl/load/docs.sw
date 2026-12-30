fn read_doc(rel: String, path: String, source: String, first_id: Int) -> ReadDoc
  var marks = []
  var refs = []
  var blocks = []
  var in_code = false
  var is_sowa = false
  var start = 0
  var code = []
  var n = 0
  for line in lines_of(source)
    n = n + 1
    text = trim_line(line)
    if starts_with(text, "```")
      if in_code && is_sowa
        blocks = blocks + [DocBlock(line: start, code: join(code, ""), steps: DocBody(steps: []))]
      if not in_code
        is_sowa = trim(drop_prefix(text, "```")) == "sowa"
        start = n + 1
        code = []
      in_code = not in_code
    else if in_code
      code = code + [line, "\n"]
    else
      if starts_with(text, "#")
        marks = marks + [DocMark(name: slug(drop_hashes(text)), line: n)]
      if contains(line, "{")
        refs = refs + line_refs(line, n)
  var id = first_id
  var parsed = []
  for b in blocks
    match syntax.parse_block(b.code, path, b.line, id)
      syntax.ParsedBlock p =>
        parsed = parsed + [b with steps: DocBody(steps: p.steps)]
        id = p.next_id
      Diag d => parsed = parsed + [b with steps: DocError(diag: d)]
  read = DocFile(rel: rel, anchors: marks.map(m => m.name), headings: marks, refs: refs, blocks: parsed)
  return ReadDoc(doc: read, next_id: id)

fn lines_of(text: String) -> List<String>
  lines = split(text, "\n")
  var out = []
  for line in lines
    if len(out) + 1 < len(lines) || line != ""
      out = out + [without_return(line)]
  return out

fn trim_line(line: String) -> String
  mark = char(65279)
  if starts_with(line, mark)
    return mark + trim(line)
  return trim(line)

fn without_return(line: String) -> String
  if not contains(line, char(13))
    return line
  cs = chars(line)
  if at(cs, len(cs) - 1) != char(13)
    return line
  var out = []
  for c in cs
    if len(out) + 1 < len(cs)
      out = out + [c]
  return join(out, "")

fn drop_hashes(text: String) -> String
  var out = text
  while starts_with(out, "#")
    out = drop_prefix(out, "#")
  return out

fn slug(title: String) -> String
  var out = []
  for c in chars(trim(title))
    if is_word(c) || c == "-"
      out = out + [lower(c)]
    else if c == " "
      out = out + ["-"]
  return join(out, "")

// Litera, cyfra albo `_`. Litera to znak, który ma małą i wielką postać.
fn is_word(c: String) -> Bool
  return only_digits(c) || c == "_" || lower(c) != upper(c)

// Odnośniki {Symbol} poza `kodem`.
fn line_refs(line: String, n: Int) -> List<DocMark>
  var out = []
  var in_tick = false
  var open = false
  var name = []
  for c in chars(line)
    if open && c == "}" && len(name) > 0
      out = out + [DocMark(name: join(name, ""), line: n)]
    if open && (is_word(c) || c == ".")
      name = name + [c]
    else
      open = false
    if c == "`"
      in_tick = not in_tick
    else if c == "{" && not in_tick
      open = true
      name = []
  return out

fn path_rules(source: String) -> List<PathRule>
  var out = []
  for raw in lines_of(source)
    line = trim(raw)
    if line != "" && not starts_with(line, "#")
      parts = words(line)
      out = out + [PathRule(pattern: at(parts, 0), words: rest(parts))]
  return out

fn words(line: String) -> List<String>
  var out = []
  for part in split(line, " ")
    out = out + split(part, "\t").filter(w => w != "")
  return out

fn rest(parts: List<String>) -> List<String>
  var out = []
  var first = true
  for p in parts
    if not first
      out = out + [p]
    first = false
  return out
