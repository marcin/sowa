fn reads(ins: Ins) -> List<Int>
  match ins
    LoadInt => return []
    LoadWide => return []
    LoadFloat => return []
    DataAt => return []
    CodeAt => return []
    OneAt => return []
    Jump => return []
    Move i => return [i.from]
    FloatUnary i => return [i.value]
    ToFloat i => return [i.value]
    FloorOf i => return [i.value]
    IntOp i => return [i.left] + operand_reg(i.right)
    SetIf i => return [i.left] + operand_reg(i.right)
    MulCheck i => return [i.left] + operand_reg(i.right)
    Select i => return [i.left] + operand_reg(i.right) + [i.yes] + maybe_reg(i.no)
    FloatBin i => return [i.left, i.right]
    FloatSetIf i => return [i.left, i.right]
    LoadIndex i => return [i.base, i.index]
    Load i => return memory_reg(i.at)
    AddressOf i => return memory_reg(i.at)
    Store i => return operand_reg(i.value) + memory_reg(i.at)
    CopyBytes i => return memory_reg(i.to) + memory_reg(i.from)
    CallFn i =>
      var out = []
      for a in i.args
        out = out + operand_reg(a)
      return out
    CheckInt i => return [i.reg]
    CheckFloat i => return [i.reg]
    Retain i => return [i.reg]
    Release i => return [i.reg]
    Fail i => return [i.error]
    Trap i => return [i.left] + operand_reg(i.right) + why_regs(i.why)
    ReleaseMemory i => return memory_reg(i.at)
    Branch i => return [i.left] + operand_reg(i.right)
    FloatBranch i => return [i.left, i.right]
    Ret i => return maybe_reg(i.value)

fn written(ins: Ins) -> MaybeReg
  match ins
    LoadInt i => return Reg(reg: i.d)
    LoadWide i => return Reg(reg: i.d)
    LoadFloat i => return Reg(reg: i.d)
    DataAt i => return Reg(reg: i.d)
    CodeAt i => return Reg(reg: i.d)
    OneAt i => return Reg(reg: i.d)
    Move i => return Reg(reg: i.d)
    FloatUnary i => return Reg(reg: i.d)
    ToFloat i => return Reg(reg: i.d)
    FloorOf i => return Reg(reg: i.d)
    IntOp i => return Reg(reg: i.d)
    SetIf i => return Reg(reg: i.d)
    MulCheck i => return Reg(reg: i.d)
    Select i => return Reg(reg: i.d)
    FloatBin i => return Reg(reg: i.d)
    FloatSetIf i => return Reg(reg: i.d)
    LoadIndex i => return Reg(reg: i.d)
    Load i => return Reg(reg: i.d)
    AddressOf i => return Reg(reg: i.d)
    CallFn i => return i.result
    _ => return NoReg

fn targets(ins: Ins) -> List<Int>
  match ins
    Jump i => return [i.to]
    Branch i => return [i.yes, i.no]
    FloatBranch i => return [i.yes, i.no]
    _ => return []

fn operand_reg(value: Operand) -> List<Int>
  match value
    InReg r => return [r.reg]
    _ => return []

fn memory_reg(at: Memory) -> List<Int>
  match at
    RegAt r => return [r.reg]
    SlotAt => return []

fn maybe_reg(value: MaybeReg) -> List<Int>
  match value
    Reg r => return [r.reg]
    NoReg => return []

fn why_regs(why: Why) -> List<Int>
  match why
    WhyInt w => return [w.reg]
    WhyRem w => return [w.reg]
    WhyAt w => return [w.index, w.length]
    _ => return []

fn clean_of(ins: Ins) -> MaybeClean
  match ins
    CallFn i => return i.clean
    CheckInt i => return CleanAt(id: i.clean)
    MulCheck i => return CleanAt(id: i.clean)
    CheckFloat i => return CleanAt(id: i.clean)
    Trap i => return CleanAt(id: i.clean)
    Fail i => return CleanAt(id: i.clean)
    _ => return NoClean

fn cleaned_regs(f: Func, ins: Ins) -> List<Int>
  var out = []
  match clean_of(ins)
    NoClean => return out
    CleanAt c =>
      var id = c.id
      while id >= 0
        x = at(f.cleans, id)
        match x.what
          HeldReg h => out = out + [h.reg]
          HeldMemory h => out = out + memory_reg(h.at)
        id = x.next
      return out
