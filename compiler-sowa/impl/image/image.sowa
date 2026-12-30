fn kind_of(types: List<String>) -> Kind
  if len(types.filter(t => t == "Server" || t == "Files" || t == "ExecutableFiles")) > 0
    return Full
  return Mini

fn read_template(files: Files, folder: String, kind: Kind) -> Template | FileError
  path = folder + "/" + lower(to_string(kind))
  bin = try files.read_bytes(path + ".bin")
  tab = try files.read_bytes(path + ".tab")
  var helpers = []
  while len(helpers) < len(tab) / 8 - 2
    helpers = helpers + [wide_at(tab, 8 + 8 * len(helpers))]
  return Template(bin: bin, code: wide_at(tab, 0), helpers: helpers, ones: wide_at(tab, len(tab) - 8))

fn max_ones() -> Int
  return 4096

fn data_base(template: Template, words: Int) -> Int
  return template.code + up(4 * words, 16)

fn up(x: Int, to: Int) -> Int
  example up(17, 16) == 32
  example up(16, 16) == 16

  return (x + to - 1) / to * to

fn placed(data: Bytes, places: List<FnPlace>, starts: Map<Int, Int>) -> Bytes
  var fields = []
  for p in places
    match get(starts, p.id)
      Int start => fields = fields + [Change(at: p.offset, value: 4 * start)]
      // Opisy z odrzuconych prób mogą wspominać funkcje, których nie ma.
      NoKey => _ = p
  return bytes(patched(data, 0, len(data), fields))

fn number_at(b: Bytes, k: Int) -> Int
  return at(b, k) + shift_left(at(b, k + 1), 8) + shift_left(at(b, k + 2), 16) + shift_left(at(b, k + 3), 24)

fn wide_at(b: Bytes, k: Int) -> Int
  return number_at(b, k) + shift_left(number_at(b, k + 4), 32)

// To samo w podpisie, gdzie najstarszy bajt stoi na początku.
fn big_at(b: Bytes, k: Int) -> Int
  return shift_left(at(b, k), 24) + shift_left(at(b, k + 1), 16) + shift_left(at(b, k + 2), 8) + at(b, k + 3)

fn number(x: Int) -> List<Int>
  example number(258) == [2, 1, 0, 0]

  return [bit_and(x, 255), bit_and(shift_right(x, 8), 255), bit_and(shift_right(x, 16), 255), shift_right(x, 24)]

fn zeros(count: Int) -> List<Int>
  var out = []
  while len(out) < count
    out = out + [0]
  return out

fn part(b: Bytes, from: Int, to: Int) -> List<Int>
  var out = []
  var k = from
  while k < to
    out = out + [at(b, k)]
    k = k + 1
  return out

type Change
  desc Miejsce w bajtach, które dostaje nową 32-bitową wartość.

  at: Int
  value: Int

// Bajty od from do to z nowymi wartościami pól.
fn patched(b: Bytes, from: Int, to: Int, fields: List<Change>) -> List<Int>
  var out = []
  var k = from
  for f in sort_by(fields, f => f.at)
    while k < f.at
      out = out + [at(b, k)]
      k = k + 1
    out = out + number(f.value)
    k = k + 4
  return out + part(b, k, to)

fn wide(k: Int, x: Int) -> List<Change>
  return [Change(at: k, value: bit_and(x, 4294967295)), Change(at: k + 4, value: shift_right(x, 32))]

type Command
  desc Polecenie z nagłówka programu: rodzaj i miejsce w pliku.

  kind: Int
  at: Int

fn commands(b: Bytes) -> List<Command>
  var out = []
  var k = 32
  while len(out) < number_at(b, 16)
    out = out + [Command(kind: number_at(b, k), at: k)]
    k = k + number_at(b, k + 4)
  return out

fn segment(b: Bytes, all: List<Command>, name: String) -> Int | BadImage
  for c in all
    if c.kind == 25 && name_at(b, c.at + 8) == name
      return c.at
  return BadImage(message: "szablon bez segmentu " + name)

fn name_at(b: Bytes, from: Int) -> String
  var out = []
  var k = from
  while k < from + 16 && at(b, k) != 0
    out = out + [char(at(b, k))]
    k = k + 1
  return join(out, "")

fn signature_at(all: List<Command>) -> Int | BadImage
  for c in all
    if c.kind == 29
      return c.at
  return BadImage(message: "szablon bez podpisu")

// Rozkłada plik: gdzie co leży w szablonie i w programie. Segment __LINKEDIT (edit) stoi zaraz za __SOWA.
type Layout
  start: Int
  old_edit: Int
  edit_end: Int
  data_at: Int
  new_edit: Int
  sign_at: Int

fn linked(template: Template, words: List<Int>, data: Bytes, name: String) -> Bytes | BadImage
  bin = template.bin
  all = commands(bin)
  sowa = try segment(bin, all, "__SOWA")
  edit = try segment(bin, all, "__LINKEDIT")
  text = try segment(bin, all, "__TEXT")
  sign = try signature_at(all)
  start = wide_at(bin, sowa + 40)
  old_edit = wide_at(bin, edit + 40)
  edit_end = number_at(bin, sign + 8)
  data_at = up(4 * len(words), 16)
  // Przed rozkazami jest 16 bajtów nagłówka.
  size = 16 + data_at + len(data)
  new_edit = start + up(size, 16384)
  sign_at = up(new_edit + edit_end - old_edit, 16)
  // Pola w pliku i w podpisie mają 32 bity.
  if sign_at > 2147483647
    return BadImage(message: "program jest za duży")
  l = Layout(start: start, old_edit: old_edit, edit_end: edit_end, data_at: data_at, new_edit: new_edit, sign_at: sign_at)
  sign_size = up(20 + directory_size(l, name), 16)

  shift = new_edit - start
  linkedit_size = sign_at + sign_size - new_edit
  // Segment wolno czytać i wykonywać (5). Jego jedyna sekcja dostaje rozmiar i cechę „same instrukcje”.
  sowa_fields = wide(sowa + 32, shift) + wide(sowa + 48, shift) + wide(sowa + 112, size) + [
    Change(at: sowa + 56, value: 5),
    Change(at: sowa + 60, value: 5),
    Change(at: sowa + 136, value: 2147484672),
  ]
  edit_address = wide(edit + 24, wide_at(bin, sowa + 24) + shift) + wide(edit + 32, up(linkedit_size, 16384))
  edit_place = wide(edit + 40, new_edit) + wide(edit + 48, linkedit_size)
  sign_fields = [Change(at: sign + 8, value: sign_at), Change(at: sign + 12, value: sign_size)]
  fields = moved_fields(bin, all, l) + sowa_fields + edit_address + edit_place + sign_fields

  head = header_end(bin)
  body = code_bytes(words, l)
  before = bytes(patched(bin, 0, head, fields)) + bytes(part(bin, head, start))
  sowa_end = zeros(new_edit - start - size)
  after = bytes(sowa_end + part(bin, old_edit, edit_end) + zeros(sign_at - (new_edit + edit_end - old_edit)))
  file = before + body + data + after
  return file + bytes(signature(bin, file, l, wide_at(bin, text + 48), name))

// Koniec poleceń w nagłówku. Tylko w nim program różni się od szablonu przed segmentem __SOWA.
fn header_end(bin: Bytes) -> Int
  return 32 + number_at(bin, 20)

// Nagłówek segmentu z przesunięciem danych i rozkazy.
fn code_bytes(words: List<Int>, l: Layout) -> Bytes
  var out = number(l.data_at) + zeros(12)
  for w in words
    out = out + number(w)
  return bytes(out + zeros(l.data_at - 4 * len(words)))

// Pola z miejscem w pliku. Te, które leżą w __LINKEDIT, przesuwają się razem z nim.
fn moved_fields(bin: Bytes, all: List<Command>, l: Layout) -> List<Change>
  var fields = []
  for c in all
    for f in offsets(c.kind)
      x = number_at(bin, c.at + f)
      if x >= l.old_edit
        fields = fields + [Change(at: c.at + f, value: x - l.old_edit + l.new_edit)]
  return fields

fn offsets(kind: Int) -> List<Int>
  // LC_SYMTAB, LC_DYSYMTAB, a potem LC_DYLD_INFO i LC_DYLD_INFO_ONLY.
  if kind == 2
    return [8, 16]
  if kind == 11
    return [32, 40, 48, 56, 64, 72]
  if kind == 34 || kind == 2147483682
    return [8, 16, 24, 32, 40]
  // FUNCTION_STARTS, DATA_IN_CODE, EXPORTS_TRIE, CHAINED_FIXUPS i podobne.
  if contains([30, 38, 41, 43, 46, 2147483699, 2147483700], kind)
    return [8]
  return []

// ---------- podpis ----------

fn page_count(l: Layout) -> Int
  return up(l.sign_at, 4096) / 4096

// Nagłówek, nazwa z zerem na końcu i skrót każdej strony przed podpisem.
fn directory_size(l: Layout, name: String) -> Int
  return 88 + len(to_bytes(name)) + 1 + 32 * page_count(l)

// Jeden blok CodeDirectory. Podpis ad hoc to same skróty stron, bez certyfikatu.
fn signature(bin: Bytes, file: Bytes, l: Layout, text_size: Int, name: String) -> List<Int>
  size = directory_size(l, name)
  hashes = size - 32 * page_count(l)
  // Wersja 2.4 z zakresem segmentu __TEXT; flagi: ad hoc i podpisany przez linker; skrót SHA-256, strona 4 KiB.
  block = [4208856256, 20 + size, 1, 0, 20]
  directory = [4208856066, size, 132096, 131074, hashes, 88, 0, page_count(l), l.sign_at, 537001996]
  rest = [0, 0, 0, 0, 0, 0, 0, 0, 0, text_size, 0, 1]
  var out = []
  for x in block + directory + rest
    out = out + big32(x)
  out = out + part(to_bytes(name), 0, len(to_bytes(name))) + [0]
  old = old_hashes(bin, l.edit_end)
  head = header_end(bin)
  var k = 0
  while k < l.sign_at
    var end = k + 4096
    if end > l.sign_at
      end = l.sign_at
    same = same_page(k, head, l)
    if same >= 0 && 32 * same + 32 <= len(old)
      out = out + part(old, 32 * same, 32 * same + 32)
    else
      out = out + part(sha256(file, k, end), 0, 32)
    k = k + 4096
  return out + zeros(up(20 + size, 16) - len(out))

// Numer takiej samej strony w szablonie, albo -1.
fn same_page(k: Int, head: Int, l: Layout) -> Int
  if k >= l.new_edit
    return (k - l.new_edit + l.old_edit) / 4096
  if k >= head && k + 4096 <= l.start
    return k / 4096
  return -1

// Skróty stron z podpisu szablonu, gdy linker liczył je tak samo: SHA-256, strony 4 KiB.
fn old_hashes(bin: Bytes, sign_at: Int) -> Bytes
  var k = 0
  while k < big_at(bin, sign_at + 8)
    entry = sign_at + 12 + 8 * k
    if big_at(bin, entry) == 0
      directory = sign_at + big_at(bin, entry + 4)
      kind = [at(bin, directory + 36), at(bin, directory + 37), at(bin, directory + 39)]
      if kind != [32, 2, 12] || big_at(bin, directory + 32) != sign_at
        return bytes([])
      from = directory + big_at(bin, directory + 16)
      return bytes(part(bin, from, from + 32 * big_at(bin, directory + 28)))
    k = k + 1
  return bytes([])
