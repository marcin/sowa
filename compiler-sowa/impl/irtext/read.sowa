type Numbered
  id: Int
  func: Func

fn read_funcs(text: String) -> List<MaybeFunc> | BadIr
  var out = []
  for part in split(text, "\n\n")
    if part != ""
      f = try read_func(split(part, "\n"))
      while len(out) < f.id
        out = out + [NoFunc]
      out = out + [f.func]
  return out

fn read_func(lines: List<String>) -> Numbered | BadIr
  head = words(at(lines, 0))
  params_end = position(head, "miejsca")
  slots_end = position(head, "bloki")
  if word(head, 0) != "fn"
    return BadIr(line: at(lines, 0))
  id = try number(head, 1)
  count = try number(head, slots_end + 1)
  // Bloki w kolejności tekstu i miejsce każdego numeru na tej liście.
  var blocks = []
  var place = empty_map()
  var order = []
  var cleans = []
  var early = []
  // Głębokość i instrukcje bieżącego bloku.
  var depth = 0
  var ins = []
  for line in lines
    w = words(line)
    match at(w, 0)
      "fn" => _ = line
      "wcześnie" =>
        param = try number(w, 2)
        early = early + [Early(cc: try compare_of(w, 1), param: param, against: try operand_at(w, 3), value: try operand_at(w, 5))]
      "sprzątanie" => cleans = cleans + [try clean_line(w)]
      _ =>
        if starts_with(line, " ")
          ins = ins + [try instruction(w)]
        else
          if len(order) > 0
            blocks = blocks + [Block(ins: ins, depth: depth)]
          ins = []
          label = try number(w, 0)
          depth = try number(w, 1)
          place = put(place, label, len(order))
          order = order + [label]
  blocks = blocks + [Block(ins: ins, depth: depth)]
  var all = []
  while len(all) < count
    match get(place, len(all))
      Int k => all = all + [at(blocks, k)]
      NoKey => all = all + [Block(ins: [], depth: 0)]
  params = try number_list(head, 3, params_end)
  slots = try number_list(head, params_end + 1, slots_end)
  regs = classes(word(head, slots_end + 3))
  func = Func(name: word(head, 2), params: params, regs: regs, slots: slots, blocks: all, order: order, cleans: cleans, early: early)
  return Numbered(id: id, func: func)

// Słowa i liczby bez nawiasów i przecinków. Zapis każdej instrukcji ma stałą kolejność, więc to wystarcza.
fn words(line: String) -> List<String>
  example words("    Load(X, 3, Mem { base: Reg(1), off: 32 })") == ["Load", "X", "3", "Mem", "base", "Reg", "1", "off", "32"]

  var text = join(split(line, "("), " ")
  for mark in [",", ")", ":", "[", "]", "{", "}"]
    text = remove(text, mark)
  return split(text, " ").filter(w => w != "")

fn word(w: List<String>, i: Int) -> String
  if i < len(w)
    return at(w, i)
  return ""

fn position(w: List<String>, name: String) -> Int
  var i = 0
  while i < len(w) && at(w, i) != name
    i = i + 1
  return i

fn bad(w: List<String>) -> BadIr
  return BadIr(line: join(w, " "))

fn number(w: List<String>, i: Int) -> Int | BadIr
  match parse_int(word(w, i))
    Int n => return n
    NotANumber => return bad(w)

fn number_list(w: List<String>, from: Int, end: Int) -> List<Int> | BadIr
  var out = []
  var i = from
  while i < end
    out = out + [try number(w, i)]
    i = i + 1
  return out

fn classes(letters: String) -> List<Class>
  return chars(letters).map(c => class_of(c))

fn class_of(letter: String) -> Class
  if letter == "f"
    return FloatClass
  return IntClass

fn clean_line(w: List<String>) -> Clean | BadIr
  rep = try number(w, 4)
  if word(w, 6) == "R"
    return Clean(rep: rep, what: HeldReg(reg: try number(w, 7)), next: try clean_at(w, 9))
  return Clean(rep: rep, what: HeldMemory(at: try memory_at(w, 7)), next: try clean_at(w, 14))

fn clean_at(w: List<String>, i: Int) -> Int | BadIr
  if word(w, i) == "4294967295"
    return -1
  return try number(w, i)

fn instruction(w: List<String>) -> Ins | BadIr
  match at(w, 0)
    "Int" =>
      d = try number(w, 1)
      match try constant(w, 2)
        Imm c => return LoadInt(d: d, value: c.value)
        WideImm c => return LoadWide(d: d, high: c.high, low: c.low)
        InReg => return bad(w)
    "Flt" =>
      d = try number(w, 1)
      match parse_float(word(w, 2))
        Float x => return LoadFloat(d: d, value: x)
        NotANumber => return bad(w)
    "Mov" => return Move(d: try number(w, 1), from: try number(w, 2))
    "Bin" => return IntOp(op: try alu_of(w, 1), d: try number(w, 2), left: try number(w, 3), right: try operand_at(w, 4))
    "FBin" =>
      return FloatBin(op: try float_op_of(w, 1), d: try number(w, 2), left: try number(w, 3), right: try number(w, 4))
    "FUn" => return FloatUnary(op: try float_fn_of(w, 1), d: try number(w, 2), value: try number(w, 3))
    "ToFloat" => return ToFloat(d: try number(w, 1), value: try number(w, 2))
    "Floor" => return FloorOf(d: try number(w, 1), value: try number(w, 2))
    "Load" => return Load(size: try size_of(w, 1), d: try number(w, 2), at: try memory_at(w, 3))
    "Store" => return Store(size: try size_of(w, 1), value: try operand_at(w, 2), at: try memory_at(w, 4))
    "LoadX" =>
      return LoadIndex(size: try size_of(w, 1), d: try number(w, 2), base: try number(w, 3), index: try number(w, 4))
    "Addr" => return AddressOf(d: try number(w, 1), at: try memory_at(w, 2))
    "Data" => return DataAt(d: try number(w, 1), offset: try number(w, 2))
    "Code" => return CodeAt(d: try number(w, 1), id: try number(w, 2))
    "One" => return OneAt(d: try number(w, 1), id: try number(w, 2))
    "Copy" => return CopyBytes(to: try memory_at(w, 1), from: try memory_at(w, 7), size: try number(w, 13))
    "Set" =>
      return SetIf(cc: try compare_of(w, 1), d: try number(w, 2), left: try number(w, 3), right: try operand_at(w, 4))
    "FSet" =>
      return FloatSetIf(cc: try compare_of(w, 1), d: try number(w, 2), left: try number(w, 3), right: try number(w, 4))
    "Sel" =>
      cc = try compare_of(w, 1)
      right = try operand_at(w, 4)
      return Select(cc: cc, d: try number(w, 2), left: try number(w, 3), right: right, yes: try number(w, 6), no: try maybe_reg_at(w, 7))
    "Call" => return try call_of(w)
    "Chk" =>
      return CheckInt(reg: try number(w, 1), low: word(w, 2) == "true", high: word(w, 3) == "true", clean: try clean_at(w, 4))
    "MulChk" =>
      return MulCheck(d: try number(w, 1), left: try number(w, 2), right: try operand_at(w, 3), clean: try clean_at(w, 5))
    "FChk" => return CheckFloat(reg: try number(w, 1), clean: try clean_at(w, 2))
    "Trap" =>
      reason = try why_at(w, 5)
      return Trap(cc: try compare_of(w, 1), left: try number(w, 2), right: try operand_at(w, 3), why: reason, clean: try clean_at(w, len(w) - 1))
    "Inc" => return Retain(reg: try number(w, 1))
    "Drop" => return Release(reg: try number(w, 1), rep: try number(w, 2))
    "DropM" => return ReleaseMemory(at: try memory_at(w, 1), rep: try number(w, 7))
    "Jmp" => return Jump(to: try number(w, 1))
    "Br" =>
      right = try operand_at(w, 3)
      return Branch(cc: try compare_of(w, 1), left: try number(w, 2), right: right, yes: try number(w, 5), no: try number(w, 6))
    "FBr" =>
      cc = try compare_of(w, 1)
      return FloatBranch(cc: cc, left: try number(w, 2), right: try number(w, 3), yes: try number(w, 4), no: try number(w, 5))
    "Ret" => return Ret(value: try maybe_reg_at(w, 1))
    "Fail" => return Fail(error: try number(w, 1), clean: try clean_at(w, 2))
    _ => return bad(w)

// Call f Help 7 args I 32 R 5 ret Some 8 err None
fn call_of(w: List<String>) -> Ins | BadIr
  id = try number(w, 3)
  var target = FnTarget(id: id) as Target
  if word(w, 2) == "Help"
    target = HelpTarget(id: id)
  var args = []
  var i = 5
  while i < len(w) && at(w, i) != "ret"
    args = args + [try operand_at(w, i)]
    i = i + 2
  result = try maybe_reg_at(w, i + 1)
  err = position(w, "err")
  if word(w, err + 1) == "None"
    return CallFn(target: target, args: args, result: result, clean: NoClean)
  return CallFn(target: target, args: args, result: result, clean: CleanAt(id: try clean_at(w, err + 2)))

fn maybe_reg_at(w: List<String>, i: Int) -> MaybeReg | BadIr
  if word(w, i) == "None"
    return NoReg
  return Reg(reg: try number(w, i + 1))

fn operand_at(w: List<String>, i: Int) -> Operand | BadIr
  if word(w, i) == "R"
    return InReg(reg: try number(w, i + 1))
  return try constant(w, i + 1)

fn memory_at(w: List<String>, i: Int) -> Memory | BadIr
  if word(w, i + 2) == "Slot"
    return SlotAt(slot: try number(w, i + 3), offset: try number(w, i + 5))
  return RegAt(reg: try number(w, i + 3), offset: try number(w, i + 5))

fn why_at(w: List<String>, i: Int) -> Why | BadIr
  match word(w, i)
    "Int" => return WhyInt(reg: try number(w, i + 1))
    "Rem" => return WhyRem(reg: try number(w, i + 1))
    "At" => return WhyAt(index: try number(w, i + 1), length: try number(w, i + 2))
    "Mul" => return WhyMul
    "Fin" => return WhyFin
    "Div" => return WhyDiv
    _ => return bad(w)

// Liczba do 64 bitów. Ta, która nie mieści się w Int, składa się z połówek.
fn constant(w: List<String>, i: Int) -> Operand | BadIr
  example constant(["-5"], 0) == Imm(value: -5)
  example constant(["-4222853101198936220"], 0) == WideImm(high: 3311757690, low: 1684109156)
  example constant(["-9223372036854775808"], 0) == WideImm(high: 2147483648, low: 0)

  text = word(w, i)
  match parse_int(text)
    Int n => return Imm(value: n)
    NotANumber => _ = text
  var high = 0
  var low = 0
  for c in chars(drop_prefix(text, "-"))
    match parse_int(c)
      Int digit =>
        next = low * 10 + digit
        high = high * 10 + next / 4294967296
        low = next % 4294967296
      NotANumber => return bad(w)
  if not starts_with(text, "-")
    return WideImm(high: high, low: low)
  if low == 0
    return WideImm(high: 4294967296 - high, low: 0)
  return WideImm(high: 4294967295 - high, low: 4294967296 - low)

fn alu_of(w: List<String>, i: Int) -> Alu | BadIr
  match word(w, i)
    "Add" => return AluAdd
    "Sub" => return AluSub
    "Mul" => return AluMul
    "And" => return AluAnd
    "Or" => return AluOr
    "Xor" => return AluXor
    "Shl" => return AluShl
    "Shr" => return AluShr
    "Div" => return AluDiv
    "Rem" => return AluRem
    _ => return bad(w)

fn float_op_of(w: List<String>, i: Int) -> FloatOp | BadIr
  match word(w, i)
    "Add" => return FloatAdd
    "Sub" => return FloatSub
    "Mul" => return FloatMul
    "Div" => return FloatDiv
    _ => return bad(w)

fn float_fn_of(w: List<String>, i: Int) -> FloatFn | BadIr
  match word(w, i)
    "Sqrt" => return FloatSqrt
    "Abs" => return FloatAbs
    _ => return bad(w)

fn size_of(w: List<String>, i: Int) -> Size | BadIr
  match word(w, i)
    "B" => return SizeB
    "W" => return SizeW
    "X" => return SizeX
    "D" => return SizeD
    _ => return bad(w)

fn compare_of(w: List<String>, i: Int) -> Compare | BadIr
  match word(w, i)
    "Eq" => return CcEq
    "Ne" => return CcNe
    "Hs" => return CcHs
    "Lo" => return CcLo
    "Mi" => return CcMi
    "Pl" => return CcPl
    "Hi" => return CcHi
    "Ls" => return CcLs
    "Ge" => return CcGe
    "Lt" => return CcLt
    "Gt" => return CcGt
    "Le" => return CcLe
    _ => return bad(w)
