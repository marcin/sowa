fn choose(w: Work) -> Work
  ways = ways_in(w)
  // Liczone dopiero wtedy, gdy obie gałęzie któregoś rozwidlenia się nadają.
  var reads = empty_map()
  var code = []
  var gone = empty_map()
  var made = 0
  for b in w.labels
    var ins = at(w.code, len(code))
    match last_ins(ins)
      Branch i =>
        match fork_of(w, code, ways, b, i)
          Fork f =>
            match both_sides(f, i, w.func, made)
              Sides s =>
                if len(reads) == 0
                  reads = read_counts(w)
                match chosen(f, i, s, reads)
                  Chosen c =>
                    ins = without_last(ins) + c.ins
                    made = c.made
                    for t in f.dead
                      gone = put(gone, t, true)
                  _ => _ = b
              _ => _ = b
          NoFork => _ = b
      _ => _ = b
    code = code + [ins]
  if len(gone) == 0
    return w
  var regs = w.func.regs
  while len(regs) < len(w.func.regs) + made
    regs = regs + [IntClass]
  return glue(without((w with code: code, func: (w.func with regs: regs)), gone))

type MaybeFork = NoFork | Fork

type Fork
  // Gałęzie bez skoku na końcu. Obie prowadzą do bloku to.
  yes: List<Ins>
  no: List<Ins>
  to: Int
  dead: List<Int>

// Rozwidlenie na końcu bloku b. Bloki z done są już zmienione.
fn fork_of(w: Work, done: List<List<Ins>>, ways: List<Int>, b: Int, i: Branch) -> MaybeFork
  if i.yes == b || i.no == b
    return NoFork
  yes = current(w, done, at(w.place, i.yes))
  no = current(w, done, at(w.place, i.no))
  yes_end = side_end(ways, i.yes, yes)
  no_end = side_end(ways, i.no, no)
  if yes_end >= 0 && yes_end == no_end
    return Fork(yes: without_last(yes), no: without_last(no), to: yes_end, dead: [i.yes, i.no])
  if yes_end == i.no
    return Fork(yes: without_last(yes), no: [], to: yes_end, dead: [i.yes])
  if no_end == i.yes
    return Fork(yes: [], no: without_last(no), to: no_end, dead: [i.no])
  return NoFork

// Dokąd prowadzi blok t, albo -1, gdy nie jest prostą gałęzią.
fn side_end(ways: List<Int>, t: Int, ins: List<Ins>) -> Int
  match last_ins(ins)
    Jump j =>
      if at(ways, t) == 1
        return j.to
      return -1
    _ => return -1

// Dlaczego gałęzi nie liczymy zawsze: za dużo działań albo działanie, którego nie wolno wykonać na zapas.
type Unfit = Costly | Unsafe

type Chosen
  ins: List<Ins>
  // Ile nowych rejestrów ma już funkcja.
  made: Int

type Pick
  d: Int
  yes: Int
  no: Int

type Sides
  yes: Plan
  // Zawiera też wszystko, co zaplanowała gałąź yes, poza now.
  no: Plan

fn both_sides(f: Fork, i: Branch, func: Func, made: Int) -> Sides | Unfit
  start = Plan(func: func, made: made, ins: [], picks: [], checks: [], cost: 0, now: [])
  yes = try side(start, f.yes, i.cc, i)
  no = try side((yes with now: []), f.no, opposite(i.cc), i)
  return Sides(yes: yes, no: no)

fn chosen(f: Fork, i: Branch, sides: Sides, reads: Uses) -> Chosen | Unfit
  yes = sides.yes
  no = sides.no
  // Rejestry potrzebne także poza gałęziami.
  var picks = []
  for s in yes.now + no.now
    a = now_of(yes.now, s.reg)
    b = now_of(no.now, s.reg)
    if (get(reads, s.reg) as Int or 0) > a.reads + b.reads && len(picks.filter(p => p.d == s.reg)) == 0
      picks = picks + [Pick(d: s.reg, yes: a.now, no: b.now)]
  // Warunek musi przetrwać do ostatniego wyboru.
  last = picks.filter(p => i.left == p.d || is_reg(i.right, p.d))
  if len(picks) > 2 || len(last) > 1
    return Costly
  ordered = picks.filter(p => i.left != p.d && not is_reg(i.right, p.d)) + last
  selects = ordered.map(p => Select(cc: i.cc, d: p.d, left: i.left, right: i.right, yes: p.yes, no: Reg(reg: p.no)) as Ins)
  return Chosen(ins: no.ins + no.picks + selects + no.checks + [Jump(to: f.to)], made: no.made)

type Plan
  func: Func
  made: Int
  ins: List<Ins>
  // Sprawdzana wartość: wynik własnej gałęzi, a gdy wybrano drugą, zero.
  picks: List<Ins>
  checks: List<Ins>
  cost: Int
  now: List<Now>

type Now
  desc Rejestr zmieniony w gałęzi: gdzie jest jego ostatnia wartość i ile razy czyta ją sama gałąź.

  reg: Int
  now: Int
  reads: Int

fn now_of(all: List<Now>, r: Int) -> Now
  for x in all
    if x.reg == r
      return x
  return Now(reg: r, now: r, reads: 0)

fn now_operand(all: List<Now>, o: Operand) -> Operand
  match o
    InReg r => return InReg(reg: now_of(all, r.reg).now)
    _ => return o

// Przepisuje gałąź na nowe rejestry. Branch to skok, który ją wybiera pod warunkiem cc.
fn side(start: Plan, ins: List<Ins>, cc: Compare, branch: Branch) -> Plan | Unfit
  if len(ins) > 10
    return Costly
  var p = start
  for i in ins
    d = len(p.func.regs) + p.made
    match i
      LoadInt x => p = try computed_side(p, x.d, x, (x with d: d), 1)
      LoadWide x => p = try computed_side(p, x.d, x, (x with d: d), 1)
      Move x => p = try computed_side(p, x.d, x, Move(d: d, from: now_of(p.now, x.from).now), 0)
      IntOp x =>
        if (x.op == AluDiv || x.op == AluRem) && x.right is InReg
          return Unsafe
        new = x with d: d, left: now_of(p.now, x.left).now, right: now_operand(p.now, x.right)
        p = try computed_side(p, x.d, x, new, 1)
      SetIf x =>
        new = x with d: d, left: now_of(p.now, x.left).now, right: now_operand(p.now, x.right)
        p = try computed_side(p, x.d, x, new, 1)
      CheckInt x =>
        value = now_of(p.now, x.reg).now
        pick = Select(cc: cc, d: d, left: branch.left, right: branch.right, yes: value, no: NoReg)
        check = x with reg: d
        now = read_by(p.now, x)
        p = p with made: p.made + 1, picks: p.picks + [pick], checks: p.checks + [check], now: now
      _ => return Unsafe
  return p

fn read_by(all: List<Now>, i: Ins) -> List<Now>
  reads = machine.reads(i)
  return all.map(x => x with reads: x.reads + len(reads.filter(r => r == x.reg)))

// new liczy to samo co old, ale na rejestrach z planu.
fn computed_side(p: Plan, d: Int, old: Ins, new: Ins, cost: Int) -> Plan | Unfit
  if p.cost + cost > 5
    return Costly
  if at(p.func.regs, d) != IntClass || is_held(p.func, d)
    return Unsafe
  value = len(p.func.regs) + p.made
  var now = read_by(p.now, old)
  if len(now.filter(x => x.reg == d)) == 0
    now = now + [Now(reg: d, now: value, reads: 0)]
  else
    now = now.map(x => moved_now(x, d, value))
  return p with made: p.made + 1, ins: p.ins + [new], cost: p.cost + cost, now: now

fn moved_now(x: Now, d: Int, value: Int) -> Now
  if x.reg == d
    return x with now: value
  return x

// Wartości, które ktoś zwalnia, zostają przy skokach.
fn is_held(f: Func, r: Int) -> Bool
  return len(f.cleans.filter(c => held_reg(c) == Reg(reg: r))) > 0
