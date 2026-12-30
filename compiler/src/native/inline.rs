// Małe funkcje trafiają w miejsce wołania. Znika koszt samego wołania, a dalsze poprawki (reuse, opt) widzą
// kod po obu stronach. Każde wołanie rozwija się najwyżej raz, więc rekurencja niczego tu nie zapętla.
use super::arm::{regs, targets};
use super::ir::*;

// Największa funkcja do wklejenia i ile kodu może przybyć w jednej funkcji (w instrukcjach).
const SMALL: usize = 40;
const ROOM: usize = 400;
// Najwięcej bajtów ramki, jakie może dołożyć wklejona funkcja: ramka rekurencji ma zostać mała.
const FRAME: u32 = 256;

struct Small {
    f: Func,
    size: usize,
    // Parametry, które funkcja zmienia, muszą dostać własny rejestr.
    written: Vec<bool>,
}

pub fn inline(fs: &mut [Option<Func>]) {
    let small: Vec<Option<Small>> = fs.iter().map(|f| f.as_ref().and_then(small)).collect();
    for f in fs.iter_mut().flatten() {
        if paste(f, &small) {
            glue(f);
        }
    }
}

fn small(f: &Func) -> Option<Small> {
    let mut size = 0;
    for &b in &f.order {
        for i in &f.blocks[b as usize].ins {
            size += match i {
                Ins::Jmp(_) | Ins::Ret(_) | Ins::Mov(..) | Ins::Int(..) => 0,
                Ins::Call { args, .. } => 2 + args.len(),
                Ins::Copy(..) | Ins::Drop(..) | Ins::DropM(..) | Ins::Inc(_) => 3,
                _ => 1,
            };
        }
        if size > SMALL {
            return None;
        }
    }
    if f.slots.iter().sum::<u32>() > FRAME {
        return None;
    }
    let mut written = vec![false; f.regs.len()];
    for &b in &f.order {
        for i in &f.blocks[b as usize].ins {
            regs(i, |_| {}, |d| written[d as usize] = true);
        }
    }
    let f = Func {
        name: String::new(),
        params: f.params.clone(),
        regs: f.regs.clone(),
        slots: f.slots.clone(),
        blocks: f.blocks.clone(),
        order: f.order.clone(),
        cleans: f.cleans.clone(),
        early: vec![],
    };
    Some(Small { f, size, written })
}

fn paste(f: &mut Func, small: &[Option<Small>]) -> bool {
    let slot = f.slots.len() as u32;
    let mut room = ROOM;
    for b in std::mem::take(&mut f.order) {
        let ins = std::mem::take(&mut f.blocks[b as usize].ins);
        let depth = f.blocks[b as usize].depth;
        f.order.push(b);
        let (mut at, mut out) = (b, vec![]);
        for i in ins {
            let (g, args, ret, err) = match &i {
                Ins::Call { f: Target::Fn(g), args, ret, err: Some(err) } => match &small[*g as usize] {
                    Some(g) if g.size <= room => (g, args, *ret, *err),
                    _ => {
                        out.push(i);
                        continue;
                    }
                },
                _ => {
                    out.push(i);
                    continue;
                }
            };
            room -= g.size;
            let label = f.blocks.len() as u32;
            let next = label + g.f.blocks.len() as u32;
            let reg = f.regs.len() as u32;
            let mut m = Moved { regs: (reg..).take(g.f.regs.len()).collect(), mems: vec![], slot, clean: f.cleans.len() as u32, err, label };
            f.regs.extend(&g.f.regs);
            for (p, a) in g.f.params.iter().zip(args) {
                let own = reg + p;
                match *a {
                    Opnd::I(x) => out.push(Ins::Int(own, x)),
                    Opnd::R(a) if g.written[*p as usize] => out.push(Ins::Mov(own, a)),
                    Opnd::R(a) => {
                        m.regs[*p as usize] = a;
                        if let Some(at) = place(&out, a) {
                            m.mems.push((a, at));
                        }
                    }
                }
            }
            // Wklejone funkcje nie działają naraz, więc dzielą te same miejsca w ramce.
            for (k, n) in g.f.slots.iter().enumerate() {
                match f.slots.get_mut(slot as usize + k) {
                    Some(have) => *have = (*have).max(*n),
                    None => f.slots.push(*n),
                }
            }
            for c in &g.f.cleans {
                let mut c = *c;
                match &mut c.what {
                    Held::R(r) => m.reg(r),
                    Held::M(x) => m.mem(x),
                }
                m.clean(&mut c.next);
                f.cleans.push(c);
            }
            out.push(Ins::Jmp(label + g.f.order[0]));
            f.blocks[at as usize].ins = std::mem::take(&mut out);
            for b in &g.f.blocks {
                let mut ins = b.ins.clone();
                for i in &mut ins {
                    m.ins(i);
                }
                if let Some(Ins::Ret(v)) = ins.last().cloned() {
                    ins.pop();
                    if let (Some(d), Some(v)) = (ret, v) {
                        ins.push(Ins::Mov(d, v));
                    }
                    ins.push(Ins::Jmp(next));
                }
                f.blocks.push(Block { ins, depth: b.depth + depth });
            }
            f.order.extend(g.f.order.iter().map(|b| label + b));
            f.blocks.push(Block { ins: vec![], depth });
            f.order.push(next);
            at = next;
        }
        f.blocks[at as usize].ins = out;
    }
    room < ROOM
}

// Miejsce w ramce, którego adres trzyma rejestr.
fn place(ins: &[Ins], r: Reg) -> Option<Mem> {
    for i in ins.iter().rev() {
        let mut d = None;
        regs(i, |_| {}, |r| d = Some(r));
        if d == Some(r) {
            return if let Ins::Addr(_, m @ Mem { base: Base::Slot(_), .. }) = i { Some(*m) } else { None };
        }
    }
    None
}

// Nowe numery wszystkiego, co należy do wklejanej funkcji.
struct Moved {
    regs: Vec<Reg>,
    // Rejestry wołającego, o których wiadomo, na jakie miejsce w ramce wskazują.
    mems: Vec<(Reg, Mem)>,
    slot: u32,
    clean: CleanId,
    err: CleanId,
    label: Label,
}

impl Moved {
    fn reg(&self, r: &mut Reg) {
        *r = self.regs[*r as usize];
    }
    fn op(&self, o: &mut Opnd) {
        if let Opnd::R(r) = o {
            self.reg(r);
        }
    }
    fn mem(&self, m: &mut Mem) {
        match &mut m.base {
            Base::Slot(s) => *s += self.slot,
            Base::Reg(r) => {
                self.reg(r);
                if let Some((_, at)) = self.mems.iter().find(|x| x.0 == *r) {
                    *m = at.at(m.off);
                }
            }
        }
    }
    // Po własnym sprzątaniu funkcji idzie sprzątanie wołającego.
    fn clean(&self, c: &mut CleanId) {
        *c = if *c == DONE { self.err } else { *c + self.clean };
    }
    fn ins(&self, i: &mut Ins) {
        use Ins::*;
        match i {
            Int(d, _) | Flt(d, _) | Data(d, _) | Code(d, _) | One(d, _) | Inc(d) | Drop(d, _) => self.reg(d),
            Mov(d, a) | FUn(_, d, a) | ToFloat(d, a) | Floor(d, a) => {
                self.reg(d);
                self.reg(a);
            }
            Bin(_, d, a, b) | Set(_, d, a, b) => {
                self.reg(d);
                self.reg(a);
                self.op(b);
            }
            Sel(_, d, a, b, x, y) => {
                self.reg(d);
                self.reg(a);
                self.op(b);
                self.reg(x);
                y.iter_mut().for_each(|y| self.reg(y));
            }
            MulChk(d, a, b, c) => {
                self.reg(d);
                self.reg(a);
                self.op(b);
                self.clean(c);
            }
            FBin(_, d, a, b) | FSet(_, d, a, b) | LoadX(_, d, a, b) => {
                self.reg(d);
                self.reg(a);
                self.reg(b);
            }
            Load(_, d, m) | Addr(d, m) => {
                self.reg(d);
                self.mem(m);
            }
            Store(_, v, m) => {
                self.op(v);
                self.mem(m);
            }
            Copy(a, b, _) => {
                self.mem(a);
                self.mem(b);
            }
            Call { args, ret, err, .. } => {
                args.iter_mut().for_each(|a| self.op(a));
                ret.iter_mut().for_each(|r| self.reg(r));
                err.iter_mut().for_each(|c| self.clean(c));
            }
            Chk(r, _, _, c) | FChk(r, c) | Fail(r, c) => {
                self.reg(r);
                self.clean(c);
            }
            Trap(_, a, b, why, c) => {
                self.reg(a);
                self.op(b);
                match why {
                    Why::Int(x) | Why::Rem(x) => self.reg(x),
                    Why::At(x, y) => {
                        self.reg(x);
                        self.reg(y);
                    }
                    Why::Mul | Why::Fin | Why::Div => {}
                }
                self.clean(c);
            }
            DropM(m, _) => self.mem(m),
            Jmp(a) => *a += self.label,
            Br(_, a, b, x, y) => {
                self.reg(a);
                self.op(b);
                *x += self.label;
                *y += self.label;
            }
            FBr(_, a, b, x, y) => {
                self.reg(a);
                self.reg(b);
                *x += self.label;
                *y += self.label;
            }
            Ret(r) => r.iter_mut().for_each(|r| self.reg(r)),
        }
    }
}

// Blok, do którego prowadzi tylko jeden skok, staje się dalszym ciągiem tego, który skacze.
pub fn glue(f: &mut Func) {
    let mut ways = vec![0u32; f.blocks.len()];
    ways[f.order[0] as usize] = 2;
    for &b in &f.order {
        if let Some(last) = f.blocks[b as usize].ins.last() {
            for t in targets(last).into_iter().flatten() {
                ways[t as usize] += 1;
            }
        }
    }
    let mut gone = vec![false; f.blocks.len()];
    for &b in &f.order {
        let b = b as usize;
        while !gone[b] {
            let Some(&Ins::Jmp(t)) = f.blocks[b].ins.last() else { break };
            let t = t as usize;
            if t == b || ways[t] != 1 || f.blocks[t].depth != f.blocks[b].depth {
                break;
            }
            gone[t] = true;
            let more = std::mem::take(&mut f.blocks[t].ins);
            f.blocks[b].ins.pop();
            f.blocks[b].ins.extend(more);
        }
    }
    f.order.retain(|b| !gone[*b as usize]);
}
