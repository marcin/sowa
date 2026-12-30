type Op = Push(n: Int) | Add | Mul | Sub | Div | Dup | Swap | Drop | Print | Jnz(to: Int) | Store(name: String) | Load(name: String) | Say(text: String) | Halt

type Vm
  stack: List<Int>
  vars: Map<String, Int>
  pc: Int
  out: List<String>
  steps: Int

type Fault = Underflow | DivZero | BadJump | Unknown

fn top(s: List<Int>, depth: Int) -> Int | Underflow
  if len(s) <= depth
    return Underflow
  return at(s, len(s) - 1 - depth)

fn pop(s: List<Int>, n: Int) -> List<Int>
  var out = []
  var i = 0
  for x in s
    if i < len(s) - n
      out = out + [x]
    i = i + 1
  return out

fn parse_op(w: List<String>) -> Op | Unknown
  match w
    ["push", n] => return Push(n: parse_int(n) as Int or 0)
    ["add"] => return Add
    ["mul"] => return Mul
    ["sub"] => return Sub
    ["div"] => return Div
    ["dup"] => return Dup
    ["swap"] => return Swap
    ["drop"] => return Drop
    ["print"] => return Print
    ["jnz", n] => return Jnz(to: parse_int(n) as Int or -1)
    ["store", v] => return Store(name: v)
    ["load", v] => return Load(name: v)
    ["halt"] => return Halt
    [a, b] =>
      if a == "say"
        return Say(text: b)
      return Unknown
    _ => return Unknown

fn binary(vm: Vm, op: Op) -> Vm | Underflow | DivZero
  a = try top(vm.stack, 1)
  b = try top(vm.stack, 0)
  var r = 0
  match op
    Add => r = a + b
    Mul => r = (a * b) % 1000003
    Sub => r = a - b
    Div =>
      if b == 0
        return DivZero
      r = a / b
    _ => r = 0
  return vm with stack: pop(vm.stack, 2) + [r], pc: vm.pc + 1

fn step(vm: Vm, op: Op, size: Int) -> Vm | Underflow | DivZero | BadJump
  match op
    Push p => return vm with stack: vm.stack + [p.n], pc: vm.pc + 1
    Add => return binary(vm, op)
    Mul => return binary(vm, op)
    Sub => return binary(vm, op)
    Div => return binary(vm, op)
    Dup =>
      x = try top(vm.stack, 0)
      return vm with stack: vm.stack + [x], pc: vm.pc + 1
    Swap =>
      x = try top(vm.stack, 0)
      y = try top(vm.stack, 1)
      return vm with stack: pop(vm.stack, 2) + [x, y], pc: vm.pc + 1
    Drop =>
      x = try top(vm.stack, 0)
      return vm with stack: pop(vm.stack, 1), pc: vm.pc + 1, out: vm.out + ["drop " + to_string(x)]
    Print =>
      x = try top(vm.stack, 0)
      return vm with out: vm.out + [to_string(x)], pc: vm.pc + 1
    Jnz j =>
      x = try top(vm.stack, 0)
      if x == 0
        return vm with pc: vm.pc + 1
      if j.to < 0 || j.to > size
        return BadJump
      return vm with pc: j.to
    Store s =>
      x = try top(vm.stack, 0)
      return vm with stack: pop(vm.stack, 1), vars: put(vm.vars, s.name, x), pc: vm.pc + 1
    Load l => return vm with stack: vm.stack + [get(vm.vars, l.name) as Int or 0], pc: vm.pc + 1
    Say s => return vm with out: vm.out + [s.text], pc: vm.pc + 1
    Halt => return vm with pc: size

fn run(src: String) -> String
  var ops = []
  for part in split(src, ";")
    words = split(trim(part), " ").filter(w => w != "")
    if len(words) > 0
      o = parse_op(words) as Op or return "nieznane polecenie: " + trim(part)
      ops = ops + [o]
  var vm = Vm(stack: [], vars: empty_map(), pc: 0, out: [], steps: 0)
  while vm.pc < len(ops)
    if vm.steps > 2000
      return "za długo, out=" + to_string(len(vm.out))
    match step(vm, at(ops, vm.pc), len(ops))
      Vm next => vm = next with steps: next.steps + 1
      Underflow => return "pusty stos w " + to_string(vm.pc) + " " + to_json(at(ops, vm.pc))
      DivZero => return "dzielenie przez zero w " + to_string(vm.pc)
      BadJump => return "zły skok w " + to_string(vm.pc)
  return join(vm.out, " ") + " | stos " + to_json(vm.stack) + " | " + to_json(vm.vars) + " | kroki " + to_string(vm.steps)

fn main(terminal: Terminal)
  programs = [
    "push 2; push 3; add; print; push 10; mul; print",
    "push 1; store acc; push 10; store i; load acc; load i; mul; store acc; load i; push 1; sub; dup; store i; jnz 4; load acc; print; say silnia",
    "push 1; push 0; div",
    "add",
    "push 1; jnz 99",
    "push 1; jnz 0",
    "push 5; dup; swap; drop; halt; print",
    "say start; push 100; push 7; swap; div; print; bzdura tutaj jest bardzo długa",
    "push 7; push 3; sub; print; swap",
    "",
  ]
  for p in programs
    terminal.write(run(p) + "\n")
