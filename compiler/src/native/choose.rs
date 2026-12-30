// Krótkie `if` bez skoku: liczą się obie gałęzie, a procesor wybiera wynik. Źle przewidziany skok kosztuje więcej
// niż kilka zbędnych działań. Tak zamieniamy tylko działania na liczbach całkowitych, bez pamięci i wołań.
use super::arm::targets;
use super::ir::*;

// Ile działań najwyżej w obu gałęziach razem i ile zmiennych może się zmienić.
const COST: usize = 5;
const OUT: usize = 2;

pub fn choose(f: &mut Func) -> bool {
    let mut ways = vec![0u32; f.blocks.len()];
    let mut likely = false;
    for &b in &f.order {
        if let Some(last) = f.blocks[b as usize].ins.last() {
            likely |= matches!(last, Ins::Br(..));
            for t in targets(last).into_iter().flatten() {
                ways[t as usize] += 1;
            }
        }
    }
    if !likely {
        return false;
    }
    let uses = super::opt::counts(f);
    // Wartości, które ktoś zwalnia, zostają przy skokach.
    let mut held = vec![false; f.regs.len()];
    for c in &f.cleans {
        if let Held::R(r) | Held::M(Mem { base: Base::Reg(r), .. }) = c.what {
            held[r as usize] = true;
        }
    }
    let mut gone = vec![false; f.blocks.len()];
    for &b in &f.order.clone() {
        let Some(&Ins::Br(cc, a, z, yes, no)) = f.blocks[b as usize].ins.last() else { continue };
        let side = |t: Label| match f.blocks[t as usize].ins.last() {
            Some(&Ins::Jmp(to)) if t != b && ways[t as usize] == 1 => Some(to),
            _ => None,
        };
        let (yes, no, to) = match (side(yes), side(no)) {
            (Some(x), Some(y)) if x == y => (Some(yes), Some(no), x),
            (Some(x), _) if x == no => (Some(yes), None, x),
            (_, Some(y)) if y == yes => (None, Some(no), y),
            _ => continue,
        };
        let dead = [yes, no];
        let [yes, no] = dead.map(|t| t.map_or(&[][..], |t| f.blocks[t as usize].ins.split_last().map_or(&[], |x| x.1)));
        let mut new = New { f, regs: f.regs.clone(), ins: vec![], sel: vec![], chk: vec![], cost: 0 };
        let (Some(yes), Some(no)) = (new.side(yes, true, &held), new.side(no, false, &held)) else { continue };
        // Rejestry potrzebne także poza gałęziami.
        let mut out: Vec<(Reg, Reg, Reg)> = vec![];
        for s in [&yes, &no] {
            for &(d, ..) in s {
                let get = |s: &[(Reg, Reg, u32)]| s.iter().find(|x| x.0 == d).map_or((d, 0), |x| (x.1, x.2));
                let (x, y) = (get(&yes), get(&no));
                if uses[d as usize].0 > x.1 + y.1 && !out.iter().any(|o| o.0 == d) {
                    out.push((d, x.0, y.0));
                }
            }
        }
        // Warunek musi przetrwać do ostatniego wyboru.
        let last = |d: Reg| a == d || z == Opnd::R(d);
        out.sort_by_key(|o| last(o.0));
        if out.len() > OUT || out.iter().filter(|o| last(o.0)).count() > 1 {
            continue;
        }
        let New { regs, mut ins, sel, chk, .. } = new;
        ins.extend(sel.into_iter().map(|(d, r, yes)| if yes { Ins::Sel(cc, d, a, z, r, None) } else { Ins::Sel(cc.not(), d, a, z, r, None) }));
        ins.extend(out.into_iter().map(|(d, x, y)| Ins::Sel(cc, d, a, z, x, Some(y))));
        ins.extend(chk);
        ins.push(Ins::Jmp(to));
        f.regs = regs;
        dead.into_iter().flatten().for_each(|t| gone[t as usize] = true);
        let code = &mut f.blocks[b as usize].ins;
        code.pop();
        code.extend(ins);
    }
    let n = f.order.len();
    f.order.retain(|b| !gone[*b as usize]);
    f.order.len() < n
}

struct New<'a> {
    f: &'a Func,
    regs: Vec<Class>,
    ins: Vec<Ins>,
    // Sprawdzana wartość: wynik własnej gałęzi, a gdy wybrano drugą, zero.
    sel: Vec<(Reg, Reg, bool)>,
    chk: Vec<Ins>,
    cost: usize,
}

impl New<'_> {
    fn reg(&mut self) -> Reg {
        self.regs.push(Class::Int);
        self.regs.len() as Reg - 1
    }
    // Przepisuje gałąź na nowe rejestry. Wynik: rejestr, jego ostatnia wartość, ile razy czyta go sama gałąź.
    fn side(&mut self, ins: &[Ins], yes: bool, held: &[bool]) -> Option<Vec<(Reg, Reg, u32)>> {
        if ins.len() > 2 * COST {
            return None;
        }
        let mut now: Vec<(Reg, Reg, u32)> = vec![];
        for i in ins {
            let mut get = |r: Reg| match now.iter_mut().find(|x| x.0 == r) {
                Some(x) => {
                    x.2 += 1;
                    x.1
                }
                None => r,
            };
            let (d, new) = match *i {
                Ins::Int(d, x) => (d, Ins::Int(0, x)),
                Ins::Mov(d, a) => (d, Ins::Mov(0, get(a))),
                Ins::Bin(Alu::Div | Alu::Rem, _, _, Opnd::R(_)) => return None,
                Ins::Bin(k, d, a, Opnd::R(b)) => (d, Ins::Bin(k, 0, get(a), Opnd::R(get(b)))),
                Ins::Bin(k, d, a, b) => (d, Ins::Bin(k, 0, get(a), b)),
                Ins::Set(cc, d, a, Opnd::R(b)) => (d, Ins::Set(cc, 0, get(a), Opnd::R(get(b)))),
                Ins::Set(cc, d, a, b) => (d, Ins::Set(cc, 0, get(a), b)),
                Ins::Chk(a, lo, hi, c) => {
                    let (a, z) = (get(a), self.reg());
                    self.sel.push((z, a, yes));
                    self.chk.push(Ins::Chk(z, lo, hi, c));
                    continue;
                }
                _ => return None,
            };
            self.cost += !matches!(new, Ins::Mov(..)) as usize;
            if self.cost > COST || held[d as usize] || self.f.regs[d as usize] != Class::Int {
                return None;
            }
            let r = self.reg();
            self.ins.push(match new {
                Ins::Int(_, x) => Ins::Int(r, x),
                Ins::Mov(_, a) => Ins::Mov(r, a),
                Ins::Bin(k, _, a, b) => Ins::Bin(k, r, a, b),
                Ins::Set(cc, _, a, b) => Ins::Set(cc, r, a, b),
                _ => return None,
            });
            match now.iter_mut().find(|x| x.0 == d) {
                Some(x) => x.1 = r,
                None => now.push((d, r, 0)),
            }
        }
        Some(now)
    }
}
