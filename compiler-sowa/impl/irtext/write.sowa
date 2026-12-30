fn show_funcs(funcs: List<MaybeFunc>) -> String
  var out = []
  var id = 0
  for f in funcs
    match f
      Func g => out = out + [show_func(g, id) + "\n\n"]
      NoFunc => _ = f
    id = id + 1
  return join(out, "")

fn show_func(f: Func, id: Int) -> String
  regs = join(f.regs.map(c => class_letter(c)), "")
  head = "fn " + to_string(id) + " " + f.name + " " + numbers(f.params) + " miejsca " + numbers(f.slots)
  var out = [head + " bloki " + to_string(len(f.blocks)) + " rejestry " + regs]
  for e in f.early
    parts = ["  wcześnie", compare(e.cc), to_string(e.param), operand(e.against), operand(e.value)]
    out = out + [join(parts, " ")]
  for b in f.order
    block = at(f.blocks, b)
    out = out + [to_string(b) + ": " + to_string(block.depth)]
    for i in block.ins
      out = out + ["    " + show_ins(i)]
  var n = 0
  for c in f.cleans
    what = held(c.what)
    out = out + ["  sprzątanie " + to_string(n) + ": Clean { rep: " + to_string(c.rep) + ", what: " + what + ", next: " + clean(c.next) + " }"]
    n = n + 1
  return join(out, "\n")

fn class_letter(c: Class) -> String
  match c
    IntClass => return "i"
    FloatClass => return "f"

fn show_ins(ins: Ins) -> String
  match ins
    LoadInt i => return call("Int", [to_string(i.d), to_string(i.value)])
    LoadWide i => return call("Int", [to_string(i.d), wide(i.high, i.low)])
    LoadFloat i => return call("Flt", [to_string(i.d), float(i.value)])
    Move i => return call("Mov", [to_string(i.d), to_string(i.from)])
    IntOp i =>
      op = drop_prefix(to_string(i.op), "Alu")
      return call("Bin", [op, to_string(i.d), to_string(i.left), operand(i.right)])
    FloatBin i =>
      op = drop_prefix(to_string(i.op), "Float")
      return call("FBin", [op, to_string(i.d), to_string(i.left), to_string(i.right)])
    FloatUnary i =>
      op = drop_prefix(to_string(i.op), "Float")
      return call("FUn", [op, to_string(i.d), to_string(i.value)])
    ToFloat i => return call("ToFloat", [to_string(i.d), to_string(i.value)])
    FloorOf i => return call("Floor", [to_string(i.d), to_string(i.value)])
    Load i => return call("Load", [size(i.size), to_string(i.d), memory(i.at)])
    Store i => return call("Store", [size(i.size), operand(i.value), memory(i.at)])
    LoadIndex i => return call("LoadX", [size(i.size), to_string(i.d), to_string(i.base), to_string(i.index)])
    AddressOf i => return call("Addr", [to_string(i.d), memory(i.at)])
    DataAt i => return call("Data", [to_string(i.d), to_string(i.offset)])
    CodeAt i => return call("Code", [to_string(i.d), to_string(i.id)])
    OneAt i => return call("One", [to_string(i.d), to_string(i.id)])
    CopyBytes i => return call("Copy", [memory(i.to), memory(i.from), to_string(i.size)])
    SetIf i => return call("Set", [compare(i.cc), to_string(i.d), to_string(i.left), operand(i.right)])
    FloatSetIf i => return call("FSet", [compare(i.cc), to_string(i.d), to_string(i.left), to_string(i.right)])
    Select i =>
      parts = [compare(i.cc), to_string(i.d), to_string(i.left), operand(i.right), to_string(i.yes), maybe_reg(i.no)]
      return call("Sel", parts)
    CallFn i =>
      args = join(i.args.map(a => operand(a)), ", ")
      return "Call { f: " + target(i.target) + ", args: [" + args + "], ret: " + maybe_reg(i.result) + ", err: " + maybe_clean(i.clean) + " }"
    CheckInt i => return call("Chk", [to_string(i.reg), to_string(i.low), to_string(i.high), clean(i.clean)])
    MulCheck i => return call("MulChk", [to_string(i.d), to_string(i.left), operand(i.right), clean(i.clean)])
    CheckFloat i => return call("FChk", [to_string(i.reg), clean(i.clean)])
    Trap i => return call("Trap", [compare(i.cc), to_string(i.left), operand(i.right), why_text(i.why), clean(i.clean)])
    Retain i => return call("Inc", [to_string(i.reg)])
    Release i => return call("Drop", [to_string(i.reg), to_string(i.rep)])
    ReleaseMemory i => return call("DropM", [memory(i.at), to_string(i.rep)])
    Jump i => return call("Jmp", [to_string(i.to)])
    Branch i => return call("Br", [compare(i.cc), to_string(i.left), operand(i.right), to_string(i.yes), to_string(i.no)])
    FloatBranch i =>
      return call("FBr", [compare(i.cc), to_string(i.left), to_string(i.right), to_string(i.yes), to_string(i.no)])
    Ret i => return call("Ret", [maybe_reg(i.value)])
    Fail i => return call("Fail", [to_string(i.error), clean(i.clean)])

fn call(name: String, parts: List<String>) -> String
  return name + "(" + join(parts, ", ") + ")"

fn numbers(xs: List<Int>) -> String
  return "[" + join(xs.map(x => to_string(x)), ", ") + "]"

fn compare(cc: Compare) -> String
  return drop_prefix(to_string(cc), "Cc")

fn size(s: Size) -> String
  return drop_prefix(to_string(s), "Size")

fn operand(o: Operand) -> String
  match o
    InReg r => return "R(" + to_string(r.reg) + ")"
    Imm i => return "I(" + to_string(i.value) + ")"
    WideImm w => return "I(" + wide(w.high, w.low) + ")"

fn memory(m: Memory) -> String
  match m
    SlotAt s => return "Mem { base: Slot(" + to_string(s.slot) + "), off: " + to_string(s.offset) + " }"
    RegAt r => return "Mem { base: Reg(" + to_string(r.reg) + "), off: " + to_string(r.offset) + " }"

fn target(t: Target) -> String
  match t
    FnTarget f => return "Fn(" + to_string(f.id) + ")"
    HelpTarget h => return "Help(" + to_string(h.id) + ")"

fn maybe_reg(r: MaybeReg) -> String
  match r
    Reg x => return "Some(" + to_string(x.reg) + ")"
    NoReg => return "None"

fn maybe_clean(c: MaybeClean) -> String
  match c
    CleanAt x => return "Some(" + clean(x.id) + ")"
    NoClean => return "None"

// Koniec listy to w ir.rs największa liczba 32-bitowa.
fn clean(id: Int) -> String
  if id < 0
    return "4294967295"
  return to_string(id)

fn held(h: Held) -> String
  match h
    HeldReg r => return "R(" + to_string(r.reg) + ")"
    HeldMemory m => return "M(" + memory(m.at) + ")"

fn why_text(w: Why) -> String
  match w
    WhyInt x => return "Int(" + to_string(x.reg) + ")"
    WhyRem x => return "Rem(" + to_string(x.reg) + ")"
    WhyAt x => return "At(" + to_string(x.index) + ", " + to_string(x.length) + ")"
    WhyMul => return "Mul"
    WhyFin => return "Fin"
    WhyDiv => return "Div"

// Liczba ze znakiem z dwóch połówek po 32 bity.
fn wide(high: Int, low: Int) -> String
  example wide(4294967295, 4294967294) == "-2"
  example wide(2147483648, 0) == "-9223372036854775808"
  example wide(2147483647, 4294967295) == "9223372036854775807"

  if high < 2147483648
    return wide_digits(high, low)
  if low == 0
    return "-" + wide_digits(4294967296 - high, 0)
  return "-" + wide_digits(4294967295 - high, 4294967296 - low)

fn wide_digits(high: Int, low: Int) -> String
  if high == 0
    return to_string(low)
  middle = (high % 1000000) * 4294967296 + low
  return wide_digits(high / 1000000, middle / 1000000) + pad_left(to_string(middle % 1000000), 6, "0")

// Zapis `{:?}` z Rusta: zawsze z kropką albo, dla liczb bardzo małych i dużych, z wykładnikiem.
fn float(x: Float) -> String
  example float(0.0125) == "0.0125"
  example float(0.0000125) == "1.25e-5"
  example float(12340000000000000000.0) == "1.234e19"

  text = to_string(x)
  if x < 0.0
    return "-" + float(0.0 - x)
  if x != 0.0 && x < 0.0001
    return with_exponent(drop_prefix(text, "0."), -1)
  if x >= 10000000000000000.0
    return with_exponent(text, len(text) - 1)
  if contains(text, ".")
    return text
  return text + ".0"

// Cyfry bez kropki; exponent to potęga dziesiątki pierwszej z nich.
fn with_exponent(digits: String, exponent: Int) -> String
  cells = chars(digits)
  var from = 0
  while at(cells, from) == "0"
    from = from + 1
  var end = len(cells)
  while at(cells, end - 1) == "0"
    end = end - 1
  var rest = ""
  var i = from + 1
  while i < end
    rest = rest + at(cells, i)
    i = i + 1
  tail = "e" + to_string(exponent - from)
  if rest == ""
    return at(cells, from) + tail
  return at(cells, from) + "." + rest + tail
