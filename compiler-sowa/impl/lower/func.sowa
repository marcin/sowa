// Każda publiczna funkcja zmienia tylko pole `gen` stanu. Praca na samym Gen jest w funkcjach gen_….

// func.rs:50
fn new_gen(name: String) -> Gen
  used = put(empty_map(), 0, true)
  depths = put(empty_map(), 0, 0)
  return Gen(name: name, params: [], regs: [], slots: [], code: [], done: [], done_at: empty_map(), depths: depths, block_count: 1, order: [0], cleans: [], cur: 0, open: true, depth: 0, kept: [], toks: 0, clean_ids: empty_map(), free: [], temps: [], placed: -1, used: used, risks: 0, soft_label: -1, soft_held: 0)

fn gen_func(g: Gen) -> Func
  whole = keep_code(g)
  var blocks = []
  var i = 0
  while i < whole.block_count
    blocks = blocks + [Block(ins: block_code(whole, i), depth: get(whole.depths, i) as Int or 0)]
    i = i + 1
  return Func(name: whole.name, params: whole.params, regs: whole.regs, slots: whole.slots, blocks: blocks, order: whole.order, cleans: whole.cleans, early: [])

fn block_code(g: Gen, block: Int) -> List<Ins>
  n = get(g.done_at, block) as Int or return []
  return at(g.done, n)

// Odkłada instrukcje bieżącego bloku.
fn keep_code(g: Gen) -> Gen
  n = len(g.done)
  return g with done: g.done + [g.code], done_at: put(g.done_at, g.cur, n), code: []

fn next_reg(s: Low) -> Int
  return len(s.gen.regs)

fn last_reg(s: Low) -> Int
  return len(s.gen.regs) - 1

// func.rs:59
fn new_int(s: Low) -> Low
  return s with gen: gen_reg(s.gen, IntClass)

// func.rs:63
fn new_float(s: Low) -> Low
  return s with gen: gen_reg(s.gen, FloatClass)

fn gen_reg(g: Gen, class: Class) -> Gen
  return g with regs: g.regs + [class]

fn int_ins(s: Low, i: Ins) -> Low
  return ins(new_int(s), i)

fn float_ins(s: Low, i: Ins) -> Low
  return ins(new_float(s), i)

fn add_param(s: Low, reg: Int) -> Low
  return s with gen: gen_param(s.gen, reg)

fn gen_param(g: Gen, reg: Int) -> Gen
  return g with params: g.params + [reg]

// func.rs:68
fn place(s: Low, size: Int) -> Low
  return s with gen: gen_place(s.gen, size)

// func.rs:79
fn temp_place(s: Low, size: Int) -> Low
  return s with gen: gen_temp(gen_place(s.gen, size))

fn last_place(s: Low) -> Memory
  return SlotAt(slot: s.gen.placed, offset: 0)

fn gen_temp(g: Gen) -> Gen
  return g with temps: g.temps + [g.placed]

fn gen_place(g: Gen, size: Int) -> Gen
  whole = (size + 15) / 16 * 16
  var i = 0
  while i < len(g.free)
    slot = at(g.free, i)
    if at(g.slots, slot) == whole
      return g with free: swap_out(g.free, i), placed: slot
    i = i + 1
  n = len(g.slots)
  return g with slots: g.slots + [whole], placed: n

// Bez elementu i; na jego miejsce wchodzi ostatni (swap_remove).
fn swap_out(xs: List<Int>, i: Int) -> List<Int>
  n = len(xs) - 1
  var out = []
  var k = 0
  while k < n
    if k == i
      out = out + [at(xs, n)]
    else
      out = out + [at(xs, k)]
    k = k + 1
  return out

// func.rs:86
fn give(s: Low, m: Memory) -> Low
  match m
    SlotAt a => return s with gen: gen_free(s.gen, a.slot)
    RegAt => return s

fn gen_free(g: Gen, slot: Int) -> Gen
  return g with free: g.free + [slot]

// func.rs:91
fn temp_count(s: Low) -> Int
  return len(s.gen.temps)

// func.rs:94
fn end_temps(s: Low, from: Int) -> Low
  if len(s.gen.temps) == from
    return s
  return s with gen: gen_end_temps(s.gen, from)

// Miejsce, w którym leży jeszcze żywa wartość, nie jest wolne.
fn gen_end_temps(g: Gen, from: Int) -> Gen
  var temps = first_ints(g.temps, from)
  var free = g.free
  var i = from
  while i < len(g.temps)
    slot = at(g.temps, i)
    if is_live(g.kept, slot)
      temps = temps + [slot]
    else
      free = free + [slot]
    i = i + 1
  return g with temps: temps, free: free

fn is_live(kept: List<Kept>, slot: Int) -> Bool
  for k in kept
    match k.what
      HeldMemory h =>
        match h.at
          SlotAt a =>
            if a.slot == slot
              return true
          RegAt => _ = 0
      HeldReg => _ = 0
  return false

// func.rs:102
fn ins(s: Low, i: Ins) -> Low
  if not s.gen.open
    return s
  return s with gen: gen_ins(s.gen, i)

fn gen_ins(g: Gen, i: Ins) -> Gen
  return g with code: g.code + [i]

fn next_label(s: Low) -> Int
  return s.gen.block_count

// func.rs:107
fn labels(s: Low, n: Int) -> Low
  var g = s
  var i = 0
  while i < n
    g = g with gen: gen_label(g.gen)
    i = i + 1
  return g

fn gen_label(g: Gen) -> Gen
  n = g.block_count
  return g with depths: put(g.depths, n, g.depth), used: put(g.used, n, false), block_count: n + 1

// func.rs:112
fn start(s: Low, to: Int) -> Low
  return s with gen: gen_start(s.gen, to)

fn gen_start(g: Gen, to: Int) -> Gen
  if not (get(g.used, to) as Bool or false)
    return g with open: false
  whole = keep_code(g)
  return whole with open: true, depths: put(whole.depths, to, whole.depth), order: whole.order + [to], cur: to

fn is_open(s: Low) -> Bool
  return s.gen.open

// func.rs:130
fn jmp(s: Low, to: Int) -> Low
  if not s.gen.open
    return s
  return s with gen: gen_close(gen_use(s.gen, to), Jump(to: to))

// func.rs:133
fn br(s: Low, cc: Compare, left: Int, right: Operand, yes: Int, no: Int) -> Low
  if not s.gen.open
    return s
  return s with gen: gen_close(gen_use(gen_use(s.gen, yes), no), Branch(cc: cc, left: left, right: right, yes: yes, no: no))

// func.rs:136
fn fbr(s: Low, cc: Compare, left: Int, right: Int, yes: Int, no: Int) -> Low
  if not s.gen.open
    return s
  return s with gen: gen_close(gen_use(gen_use(s.gen, yes), no), FloatBranch(cc: cc, left: left, right: right, yes: yes, no: no))

// func.rs:139
fn ret(s: Low, value: MaybeReg) -> Low
  if not s.gen.open
    return s
  return s with gen: gen_close(s.gen, Ret(value: value))

// func.rs:142
fn fail(s: Low, error: Int) -> Low
  c = clean_id(s)
  g = risk(s)
  if not g.gen.open
    return g
  return g with gen: gen_close(g.gen, Fail(error: error, clean: c))

fn gen_use(g: Gen, to: Int) -> Gen
  return g with used: put(g.used, to, true)

fn gen_close(g: Gen, i: Ins) -> Gen
  return g with code: g.code + [i], open: false

// func.rs:146
fn deeper(s: Low, by: Int) -> Low
  return s with gen: gen_deeper(s.gen, by)

fn gen_deeper(g: Gen, by: Int) -> Gen
  return g with depth: g.depth + by

// func.rs:163
fn clean_id(s: Low) -> Int
  return last_clean(s.gen)

// func.rs:164
fn risk(s: Low) -> Low
  return s with gen: gen_risk(s.gen)

fn gen_risk(g: Gen) -> Gen
  return g with risks: g.risks + 1

fn last_clean(g: Gen) -> Int
  n = len(g.kept)
  if n == 0
    return -1
  return at(g.kept, n - 1).id

// func.rs:167
fn hold(s: Low, what: Held, rep: Int) -> Low
  return s with gen: gen_hold(s.gen, what, rep)

fn gen_hold(g: Gen, what: Held, rep: Int) -> Gen
  tok = g.toks + 1
  return gen_keep((g with toks: tok), tok, what, rep)

fn last_tok(s: Low) -> Int
  return s.gen.toks

// Dopisuje wartość na koniec trzymanych i nadaje jej listę zwalniania.
// func.rs:152
fn gen_keep(g: Gen, tok: Int, what: Held, rep: Int) -> Gen
  next = last_clean(g)
  key = clean_key(what, rep, next)
  match get(g.clean_ids, key)
    Int id => return g with kept: g.kept + [Kept(tok: tok, what: what, rep: rep, id: id)]
    NoKey =>
      id = len(g.cleans)
      return g with cleans: g.cleans + [Clean(rep: rep, what: what, next: next)], clean_ids: put(g.clean_ids, key, id), kept: g.kept + [Kept(tok: tok, what: what, rep: rep, id: id)]

fn clean_key(what: Held, rep: Int, next: Int) -> String
  match what
    HeldReg h => return "r" + to_string(h.reg) + ":" + to_string(rep) + ":" + to_string(next)
    HeldMemory h =>
      match h.at
        SlotAt a => return "s" + to_string(a.slot) + "." + to_string(a.offset) + ":" + to_string(rep) + ":" + to_string(next)
        RegAt a => return "m" + to_string(a.reg) + "." + to_string(a.offset) + ":" + to_string(rep) + ":" + to_string(next)

// func.rs:176
fn let_go(s: Low, tok: Int) -> Low
  if not is_kept(s.gen.kept, tok)
    return bug(s, "wartość bez właściciela")
  return s with gen: gen_let_go(s.gen, tok)

fn is_kept(kept: List<Kept>, tok: Int) -> Bool
  var i = len(kept) - 1
  while i >= 0
    if at(kept, i).tok == tok
      return true
    i = i - 1
  return false

fn gen_let_go(g: Gen, tok: Int) -> Gen
  all = g.kept
  var out = g with kept: []
  var found = false
  for k in all
    if k.tok == tok
      found = true
    else if found
      out = gen_keep(out, k.tok, k.what, k.rep)
    else
      out = add_kept(out, k)
  return out

fn add_kept(g: Gen, k: Kept) -> Gen
  return g with kept: g.kept + [k]

// func.rs:187
fn to_bottom(s: Low, tok: Int) -> Low
  for k in s.gen.kept
    if k.tok == tok
      g = let_go(s, tok)
      return g with gen: gen_bottom(g.gen, k)
  return bug(s, "wartość bez właściciela")

fn gen_bottom(g: Gen, low: Kept) -> Gen
  all = g.kept
  var out = gen_keep((g with kept: []), low.tok, low.what, low.rep)
  for k in all
    out = gen_keep(out, k.tok, k.what, k.rep)
  return out

// func.rs:200
fn restore(s: Low, kept: List<Kept>) -> Low
  return s with gen: gen_restore(s.gen, kept)

fn gen_restore(g: Gen, kept: List<Kept>) -> Gen
  return g with kept: kept

// func.rs:203
fn held_count(s: Low) -> Int
  return len(s.gen.kept)

// func.rs:206
fn drop_what(s: Low, what: Held, rep: Int) -> Low
  match what
    HeldReg h => return ins(s, Release(reg: h.reg, rep: rep))
    HeldMemory h => return ins(s, ReleaseMemory(at: h.at, rep: rep))

// func.rs:213
fn drop_tok(s: Low, tok: Int) -> Low
  for k in s.gen.kept
    if k.tok == tok
      return drop_what(let_go(s, tok), k.what, k.rep)
  return bug(s, "wartość bez właściciela")

// func.rs:218
fn drop_down_to(s: Low, n: Int, skip: Toks) -> Low
  kept = s.gen.kept
  var g = s
  var i = len(kept) - 1
  while i >= n
    k = at(kept, i)
    if not has_key(skip, k.tok)
      g = drop_what(g, k.what, k.rep)
    i = i - 1
  return g

// func.rs:225
fn forget_to(s: Low, n: Int) -> Low
  return restore(s, first_kept(s.gen.kept, n))

// func.rs:233
fn in_range(s: Low, reg: Int, low: Bool, high: Bool) -> Low
  no = s.gen.soft_label
  if no < 0 || s.gen.soft_held != held_count(s)
    c = clean_id(s)
    return ins(risk(s), CheckInt(reg: reg, low: low, high: high, clean: c))
  var g = s
  if low
    g = in_soft(g, reg, CcLt, -facts.max_safe(), no)
  if high
    g = in_soft(g, reg, CcGt, facts.max_safe(), no)
  return g

fn in_soft(s: Low, reg: Int, cc: Compare, edge: Int, no: Int) -> Low
  ok = next_label(s)
  return start(br(labels(s, 1), cc, reg, Imm(value: edge), no, ok), ok)

fn set_soft(s: Low, label: Int, held: Int) -> Low
  return s with gen: gen_soft(s.gen, label, held)

fn gen_soft(g: Gen, label: Int, held: Int) -> Gen
  return g with soft_label: label, soft_held: held

// func.rs:246
fn mark(s: Low) -> GenMark
  g = s.gen
  var n = 0
  if g.open
    n = len(g.code)
  return GenMark(blocks: g.block_count, order: len(g.order), cur: g.cur, ins: n, risks: g.risks, depth: g.depth)

// func.rs:250
fn risky(s: Low, m: GenMark) -> Bool
  return s.gen.risks != m.risks

// func.rs:253
fn undo(s: Low, m: GenMark) -> Low
  return s with gen: gen_undo(s.gen, m)

// Listy zwalniania mogły wspominać wycofane rejestry; nikt już ich nie używa.
fn gen_undo(g: Gen, m: GenMark) -> Gen
  var code = g.code
  if g.cur != m.cur
    code = block_code(g, m.cur)
  var done_at = drop_key(g.done_at, m.cur)
  var i = m.blocks
  while i < g.block_count
    done_at = drop_key(done_at, i)
    i = i + 1
  return g with code: first_ins(code, m.ins), done_at: done_at, block_count: m.blocks, order: first_ints(g.order, m.order), cur: m.cur, open: true, depth: m.depth, risks: m.risks

fn first_ints(xs: List<Int>, n: Int) -> List<Int>
  if len(xs) <= n
    return xs
  var out = []
  var i = 0
  while i < n
    out = out + [at(xs, i)]
    i = i + 1
  return out

fn first_ins(xs: List<Ins>, n: Int) -> List<Ins>
  if len(xs) <= n
    return xs
  var out = []
  var i = 0
  while i < n
    out = out + [at(xs, i)]
    i = i + 1
  return out

fn first_kept(xs: List<Kept>, n: Int) -> List<Kept>
  if len(xs) <= n
    return xs
  var out = []
  var i = 0
  while i < n
    out = out + [at(xs, i)]
    i = i + 1
  return out
