// Poprawki gotowego kodu pośredniego, zanim arm.rs rozda rejestry. Każda widzi najwyżej jeden blok i jego
// następnik, więc całość kosztuje tyle, co jedno przejście po funkcji.
use super::arm::{regs, targets};
use super::choose::choose;
use super::inline::glue;
use super::ir::*;
use super::reuse::{reuse, unused};

pub fn tidy(f: &mut Func) {
    let uses = counts(f);
    for &b in &f.order {
        straight(&mut f.blocks[b as usize].ins, &uses);
    }
    reuse(f);
    let mut uses = counts(f);
    unused(f, &mut uses);
    for &b in &f.order {
        parity(&mut f.blocks[b as usize].ins, &uses);
    }
    early(f);
    if choose(f) {
        glue(f);
    }
    rotate(f);
    shorten(f);
}

// Ile razy rejestr jest czytany i zapisywany.
pub fn counts(f: &Func) -> Vec<(u32, u32)> {
    let mut uses = vec![(0u32, 0u32); f.regs.len()];
    for &b in &f.order {
        for i in &f.blocks[b as usize].ins {
            count(i, &mut uses);
        }
    }
    for c in &f.cleans {
        if let Held::R(r) | Held::M(Mem { base: Base::Reg(r), .. }) = c.what {
            uses[r as usize].0 += 1000;
        }
    }
    uses
}
fn count(i: &Ins, n: &mut [(u32, u32)]) {
    let mut d = None;
    regs(i, |r| n[r as usize].0 += 1, |r| d = Some(r));
    if let Some(d) = d {
        n[d as usize].1 += 1;
    }
}

// t = a + 1; sprawdzenie t; v = t  →  v = a + 1; sprawdzenie v. Błąd kończy funkcję, więc nikt już nie
// zobaczy, że v ma nową wartość za wcześnie.
fn straight(ins: &mut Vec<Ins>, uses: &[(u32, u32)]) {
    let mut j = 0;
    while j < ins.len() {
        let Ins::Mov(v, t) = ins[j] else {
            j += 1;
            continue;
        };
        // Same sprawdzenia między zapisem t a przeniesieniem.
        let mut i = j;
        while i > 0 && matches!(ins[i - 1], Ins::Chk(x, ..) | Ins::FChk(x, _) if x == t) {
            i -= 1;
        }
        if v == t || i == 0 || uses[t as usize] != ((j - i) as u32 + 1, 1) || !retarget(&mut ins[i - 1], t, v) {
            j += 1;
            continue;
        }
        for x in &mut ins[i..j] {
            if let Ins::Chk(x, ..) | Ins::FChk(x, _) = x {
                *x = v;
            }
        }
        ins.remove(j);
    }
}
fn retarget(i: &mut Ins, t: Reg, v: Reg) -> bool {
    use Ins::*;
    match i {
        Bin(_, d, ..) | FBin(_, d, ..) | FUn(_, d, _) | Int(d, _) | Flt(d, _) | ToFloat(d, _) | Load(_, d, _) | LoadX(_, d, ..) | MulChk(d, ..) if *d == t => {
            *d = v;
            true
        }
        _ => false,
    }
}

// x % 8 == 0  →  x & 7 == 0: to samo także dla liczb ujemnych.
fn parity(ins: &mut [Ins], uses: &[(u32, u32)]) {
    let n = ins.len();
    if n < 2 {
        return;
    }
    let Ins::Br(Cc::Eq | Cc::Ne, r, Opnd::I(0), ..) = ins[n - 1] else { return };
    if let Ins::Bin(op @ Alu::Rem, d, _, Opnd::I(k)) = &mut ins[n - 2] {
        if *d == r && uses[r as usize] == (1, 1) && *k > 1 && *k & (*k - 1) == 0 {
            *op = Alu::And;
            *k -= 1;
        }
    }
}

// Pętla sprawdza warunek na końcu, a nie skacze po niego na początek: jeden skok mniej na obrót.
fn rotate(f: &mut Func) {
    const SHORT: usize = 6;
    let mut place = vec![usize::MAX; f.blocks.len()];
    for (k, &b) in f.order.iter().enumerate() {
        place[b as usize] = k;
    }
    for (k, &b) in f.order.iter().enumerate() {
        let Some(Ins::Jmp(to)) = f.blocks[b as usize].ins.last() else { continue };
        let to = *to as usize;
        if place[to] >= k {
            continue;
        }
        let head = &f.blocks[to].ins;
        if head.len() <= SHORT && matches!(head.last(), Some(Ins::Br(..) | Ins::FBr(..))) {
            let head = head.clone();
            let ins = &mut f.blocks[b as usize].ins;
            ins.pop();
            ins.extend(head);
        }
    }
}

// Krótkie drogi od wejścia do wyniku, np. `if n < 2: return n`, nie potrzebują ramki ani zachowanych rejestrów.
fn early(f: &mut Func) {
    let first = f.order[0];
    let mut at = first;
    for _ in 0..8 {
        let int = |r: Reg| f.params.contains(&r) && f.regs[r as usize] == Class::Int;
        match f.blocks[at as usize].ins[..] {
            [Ins::Jmp(to)] => at = to,
            [Ins::Br(cc, a, b, yes, no)] if int(a) && op_int(b, &int) => {
                let (cc, v, to) = match (known(f, yes, &int), known(f, no, &int)) {
                    (Some(v), _) => (cc, v, no),
                    (_, Some(v)) => (cc.not(), v, yes),
                    _ => return,
                };
                f.early.push((cc, a, b, v));
                f.blocks[first as usize].ins = vec![Ins::Jmp(to)];
                at = to;
            }
            _ => return,
        }
    }
}
fn op_int(o: Opnd, int: &dyn Fn(Reg) -> bool) -> bool {
    match o {
        Opnd::I(_) => true,
        Opnd::R(r) => int(r),
    }
}
// Wynik funkcji od tego bloku, gdy to stała albo parametr.
fn known(f: &Func, mut at: Label, int: &dyn Fn(Reg) -> bool) -> Option<Opnd> {
    let mut vals: Vec<(Reg, Opnd)> = vec![];
    for _ in 0..6 {
        for i in &f.blocks[at as usize].ins {
            let get = |r: Reg| vals.iter().rev().find(|v| v.0 == r).map_or(Opnd::R(r), |v| v.1);
            match *i {
                Ins::Int(d, x) => vals.push((d, Opnd::I(x))),
                Ins::Mov(d, s) => vals.push((d, get(s))),
                Ins::Ret(Some(r)) if f.regs[r as usize] == Class::Int => return Some(get(r)).filter(|v| op_int(*v, int)),
                Ins::Jmp(to) => at = to,
                _ => return None,
            }
        }
    }
    None
}

// Skok do bloku, który tylko skacze dalej, idzie od razu do celu. Bloki, do których nic nie prowadzi, znikają.
fn shorten(f: &mut Func) {
    let end = |mut l: Label| {
        for _ in 0..8 {
            match f.blocks[l as usize].ins[..] {
                [Ins::Jmp(to)] => l = to,
                _ => break,
            }
        }
        l
    };
    let to: Vec<Label> = (0..f.blocks.len() as u32).map(end).collect();
    let mut seen = vec![false; f.blocks.len()];
    let mut todo = vec![f.order[0]];
    while let Some(b) = todo.pop() {
        if std::mem::replace(&mut seen[b as usize], true) {
            continue;
        }
        let Some(last) = f.blocks[b as usize].ins.last_mut() else { continue };
        match last {
            Ins::Jmp(a) => *a = to[*a as usize],
            Ins::Br(.., a, b) | Ins::FBr(.., a, b) => (*a, *b) = (to[*a as usize], to[*b as usize]),
            _ => {}
        }
        todo.extend(targets(last).into_iter().flatten());
    }
    f.order.retain(|b| seen[*b as usize]);
}
