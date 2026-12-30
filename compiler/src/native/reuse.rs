// Drugi odczyt tego samego pola, to samo działanie i to samo sprawdzenie: bierzemy wynik pierwszego.
// Fakty znane na końcu bloku przechodzą do następnego, gdy tamten ma tylko jedno wejście, więc całość to
// jedno przejście po funkcji.
use super::arm::{regs, targets};
use super::ir::*;

#[derive(Clone, Copy, PartialEq)]
enum Fact {
    // Pod adresem leży wartość rejestru.
    Load(Size, Mem, Reg),
    Bin(Alu, Reg, Opnd, Reg),
    // Pierwszy rejestr jest kopią drugiego.
    Same(Reg, Reg),
    // Int w zakresie z tej strony (dół, góra).
    Chk(Reg, bool, bool),
    // Indeks mieści się w długości.
    In(Reg, Opnd),
}

// Ile faktów pamiętamy: starsze i tak rzadko się przydają, a dłużej trzymałyby rejestry.
const MANY: usize = 24;

pub fn reuse(f: &mut Func) {
    let n = f.blocks.len();
    let mut ways = vec![0u32; n];
    // Czy adres miejsca w ramce trafia gdzieś poza argumenty pomocników. Wtedy zapis do ramki może zmienić
    // to, co czytamy przez rejestr.
    let mut frame = vec![false; f.regs.len()];
    let mut mixed = false;
    for &b in &f.order {
        for i in &f.blocks[b as usize].ins {
            if let Ins::Addr(d, Mem { base: Base::Slot(_), .. }) = i {
                frame[*d as usize] = true;
            }
        }
    }
    for &b in &f.order {
        for i in &f.blocks[b as usize].ins {
            if !matches!(i, Ins::Call { .. }) {
                regs(i, |r| mixed |= frame[r as usize], |_| {});
            }
            for t in targets(i).into_iter().flatten() {
                ways[t as usize] += 1;
            }
        }
    }
    ways[f.order[0] as usize] += 2;
    let mut ends: Vec<Vec<Fact>> = vec![vec![]; n];
    for k in 0..f.order.len() {
        let b = f.order[k] as usize;
        let mut known = Known { facts: std::mem::take(&mut ends[b]), mixed };
        let ins = &mut f.blocks[b].ins;
        ins.retain_mut(|i| known.step(i));
        if let Some(last) = ins.last() {
            for t in targets(last).into_iter().flatten() {
                if ways[t as usize] == 1 {
                    ends[t as usize] = known.facts.clone();
                }
            }
        }
    }
}

struct Known {
    facts: Vec<Fact>,
    mixed: bool,
}

impl Known {
    fn first(&self, r: Reg) -> Reg {
        self.facts.iter().find_map(|f| matches!(f, Fact::Same(a, _) if *a == r).then(|| if let Fact::Same(_, b) = f { *b } else { r })).unwrap_or(r)
    }
    fn add(&mut self, f: Fact) {
        if self.facts.len() == MANY {
            self.facts.remove(0);
        }
        self.facts.push(f);
    }
    // Rejestr dostaje nową wartość.
    fn forget(&mut self, r: Reg) {
        let op = |o: &Opnd| *o == Opnd::R(r);
        self.facts.retain(|f| match f {
            Fact::Load(_, m, d) => *d != r && m.base != Base::Reg(r),
            Fact::Bin(_, a, b, d) => *a != r && *d != r && !op(b),
            Fact::Same(a, b) => *a != r && *b != r,
            Fact::Chk(a, ..) => *a != r,
            Fact::In(a, b) => *a != r && !op(b),
        });
    }
    // Zapis pod adres.
    fn wrote(&mut self, to: Mem, len: i32) {
        let mixed = self.mixed;
        self.facts.retain(|f| {
            let Fact::Load(size, m, _) = f else { return true };
            let n = match size {
                Size::B => 1,
                Size::W => 4,
                _ => 8,
            };
            let apart = m.off + n <= to.off || to.off + len <= m.off;
            match (m.base, to.base) {
                (a, b) if a == b => apart,
                (Base::Slot(_), Base::Slot(_)) => true,
                (Base::Reg(_), Base::Reg(_)) => false,
                _ => !mixed,
            }
        });
    }
    // Zmienia się licznik któregoś bloku.
    fn counted(&mut self) {
        self.facts.retain(|f| !matches!(f, Fact::Load(_, Mem { base: Base::Reg(_), off: 0 }, _)));
    }
    // Zwraca, czy instrukcja zostaje.
    fn step(&mut self, i: &mut Ins) -> bool {
        self.swap(i);
        let mut new = None;
        match i {
            Ins::Load(size, d, m) => {
                let had = self.facts.iter().find_map(|f| match f {
                    Fact::Load(s, x, r) if s == size && x == m => Some(*r),
                    _ => None,
                });
                let d = *d;
                match had {
                    Some(r) if r == d => return false,
                    Some(r) => {
                        *i = Ins::Mov(d, r);
                        new = Some(Fact::Same(d, r));
                    }
                    None if m.base != Base::Reg(d) => new = Some(Fact::Load(*size, *m, d)),
                    None => {}
                }
            }
            Ins::Bin(op, d, a, b) => {
                let had = self.facts.iter().find_map(|f| match f {
                    Fact::Bin(o, x, y, r) if o == op && x == a && y == b => Some(*r),
                    _ => None,
                });
                let d = *d;
                match had {
                    Some(r) if r == d => return false,
                    Some(r) => {
                        *i = Ins::Mov(d, r);
                        new = Some(Fact::Same(d, r));
                    }
                    None if *a != d && *b != Opnd::R(d) => new = Some(Fact::Bin(*op, *a, *b, d)),
                    None => {}
                }
            }
            Ins::Mov(d, s) => {
                if d == s {
                    return false;
                }
                new = Some(Fact::Same(*d, *s));
            }
            Ins::Chk(r, low, high, _) => {
                for f in &self.facts {
                    if let Fact::Chk(x, a, b) = f {
                        if x == r {
                            *low &= !a;
                            *high &= !b;
                        }
                    }
                }
                if !*low && !*high {
                    return false;
                }
                self.add(Fact::Chk(*r, *low, *high));
            }
            Ins::Trap(Cc::Hs, a, b, Why::At(..), _) => {
                let f = Fact::In(*a, *b);
                if self.facts.contains(&f) {
                    return false;
                }
                self.add(f);
            }
            Ins::Store(size, v, m) => {
                self.wrote(*m, 8);
                if let (Size::X | Size::D, Opnd::R(r)) = (*size, *v) {
                    self.add(Fact::Load(*size, *m, r));
                }
            }
            Ins::Copy(to, _, n) => self.wrote(*to, *n as i32),
            // Po wołaniu nie trzymamy niczego: to, co czekałoby na użycie, zajmowałoby zachowywane rejestry.
            Ins::Call { .. } => self.facts.clear(),
            Ins::Inc(_) | Ins::Drop(..) | Ins::DropM(..) => self.counted(),
            _ => {}
        }
        let mut d = None;
        regs(i, |_| {}, |r| d = Some(r));
        if let Some(d) = d {
            self.forget(d);
        }
        if let Some(f) = new {
            self.add(f);
        }
        true
    }
    // Czyta oryginał zamiast kopii, więc kopia często staje się zbędna.
    fn swap(&self, i: &mut Ins) {
        use Ins::*;
        if !self.facts.iter().any(|f| matches!(f, Fact::Same(..))) {
            return;
        }
        let r = |x: &mut Reg| *x = self.first(*x);
        let o = |x: &mut Opnd| {
            if let Opnd::R(x) = x {
                r(x)
            }
        };
        let m = |x: &mut Mem| {
            if let Base::Reg(x) = &mut x.base {
                r(x)
            }
        };
        match i {
            Mov(_, a) | FUn(_, _, a) | ToFloat(_, a) | Floor(_, a) | Chk(a, ..) | FChk(a, _) => r(a),
            Bin(_, _, a, b) | Set(_, _, a, b) | MulChk(_, a, b, _) | Br(_, a, b, ..) => {
                r(a);
                o(b)
            }
            FBin(_, _, a, b) | FSet(_, _, a, b) | LoadX(_, _, a, b) | FBr(_, a, b, ..) => {
                r(a);
                r(b)
            }
            Load(_, _, a) => m(a),
            Store(_, v, a) => {
                o(v);
                m(a)
            }
            Copy(a, b, _) => {
                m(a);
                m(b)
            }
            Trap(_, a, b, why, _) => {
                r(a);
                o(b);
                match why {
                    Why::Int(x) | Why::Rem(x) => r(x),
                    Why::At(x, y) => {
                        r(x);
                        r(y)
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

// Usuwa działania, których wyniku nikt nie czyta. uses: ile razy rejestr jest czytany.
pub fn unused(f: &mut Func, uses: &mut [(u32, u32)]) {
    for k in (0..f.order.len()).rev() {
        let ins = &mut f.blocks[f.order[k] as usize].ins;
        let mut gone = false;
        for i in ins.iter_mut().rev() {
            if let Ins::Load(_, d, _) | Ins::Mov(d, _) | Ins::Bin(_, d, ..) | Ins::Int(d, _) | Ins::Set(_, d, ..) = i {
                if uses[*d as usize].0 == 0 {
                    uses[*d as usize].1 -= 1;
                    regs(i, |r| uses[r as usize].0 -= 1, |_| {});
                    // Pusta instrukcja; znika niżej.
                    *i = Ins::Mov(0, 0);
                    gone = true;
                }
            }
        }
        if gone {
            ins.retain(|i| !matches!(i, Ins::Mov(0, 0)));
        }
    }
}
