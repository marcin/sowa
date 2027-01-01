// Kod maszynowy ARM64 z kodu pośredniego: przydział rejestrów i zapis instrukcji.
//
// Przydział (linear scan): każdy wirtualny rejestr żyje w jednym ciągłym odcinku kodu i przez cały ten czas
// ma jedno miejsce: rejestr albo ramkę. Gdy rejestrów brakuje, do ramki idzie ten najrzadziej używany,
// przy czym użycia w pętlach liczą się więcej.
//
// Rejestry stałe: x15–x17 i d29–d31 robocze, x18 należy do systemu, x28 = 2⁵³−1, d15 = nieskończoność.
// Funkcja oddaje wynik w x0 albo d0, a błąd w x1 (0: brak błędu). Tak samo funkcje runtime.

use crate::runtime::tr;
use super::ir::*;
use std::collections::HashMap;

const SP: u32 = 31;
const ZR: u32 = 31;
const S0: u32 = 16;
const S1: u32 = 17;
const S2: u32 = 15;
const KMAX: u32 = 28;
const FINF: u32 = 15;
const FP: u32 = 29;
const LR: u32 = 30;
const INTS: [u32; 24] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 19, 20, 21, 22, 23, 24, 25, 26, 27];
const INT_FREE: usize = 15;
const FLOATS: [u32; 28] = [0, 1, 2, 3, 4, 5, 6, 7, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 8, 9, 10, 11, 12, 13, 14];
const FLOAT_FREE: usize = 21;
// Rodzaje wartości o stałych numerach w tablicy reps; dalej są listy i rekordy.
pub const REP_DYN: u32 = 0;
pub const REP_STR: u32 = 1;
// Wartości dynamiczne o mniejszym numerze rodzaju niczego nie trzymają (kolejność V w runtime.rs).
const FIRST_HELD: u32 = 7;
const TAG_BUF: u32 = 16;

// Do czego odnosi się instrukcja; adresy wpisuje na końcu Code::link.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sym {
    Fn(u32),
    Help(u32),
    Data(u32),
    One(u32),
    Thunk(Thunk),
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Thunk {
    // Zwolnienie wartości: x0 adres, x1 rodzaj. Zachowuje pozostałe rejestry, a Float także rejestry Float.
    Free,
    FreeF,
    // Wołanie x16 z argumentami w x0, x1. Zachowuje pozostałe rejestry.
    Keep,
}
#[derive(Clone, Copy, PartialEq)]
enum Rel {
    Call,
    // adrp + add.
    Page,
}

// Funkcje runtime, które woła sam generator kodu.
#[derive(Clone, Copy)]
pub struct Helps {
    pub free: u32,
    pub err_int: u32,
    pub err_mul: u32,
    pub err_fin: u32,
    pub err_div: u32,
    pub err_at: u32,
    pub err_rem: u32,
}

#[derive(Default)]
pub struct Code {
    pub w: Vec<u32>,
    rels: Vec<(usize, Rel, Sym)>,
    fns: HashMap<u32, usize>,
    thunks: HashMap<Thunk, usize>,
}

fn imm12(x: i64) -> Option<u32> {
    match x {
        0..=0xfff => Some((x as u32) << 10),
        _ if x & 0xfff == 0 && (0..=0xfff000).contains(&x) => Some(1 << 22 | (x as u32 >> 12) << 10),
        _ => None,
    }
}
// Stała dla and/orr/eor: powtórzony wzór z jednym ciągiem jedynek.
fn bitmask(x: u64) -> Option<u32> {
    if x == 0 || x == !0 {
        return None;
    }
    let mut size = 64;
    while size > 2 {
        let h = size / 2;
        let m = (1u64 << h) - 1;
        if x & m != x >> h & m {
            break;
        }
        size = h;
    }
    let m = if size == 64 { !0 } else { (1u64 << size) - 1 };
    let v = x & m;
    let ones = v.count_ones();
    // Obrót, po którym jedynki stoją od bitu 0.
    let rot = (0..size).find(|r| {
        let y = if *r == 0 { v } else { (v >> r | v << (size - r)) & m };
        y == if ones == 64 { !0 } else { (1u64 << ones) - 1 }
    })?;
    let immr = (size - rot) % size;
    let (n, imms) = if size == 64 { (1, ones - 1) } else { (0, (!(size * 2 - 1) & 0x3f) | (ones - 1)) };
    Some(n << 22 | immr << 16 | imms << 10)
}

impl Code {
    fn e(&mut self, x: u32) {
        self.w.push(x);
    }
    fn rrr(&mut self, op: u32, d: u32, n: u32, m: u32) {
        self.e(op | m << 16 | n << 5 | d);
    }
    fn mov(&mut self, d: u32, s: u32) {
        if d != s {
            self.rrr(0xaa00_0000, d, ZR, s);
        }
    }
    fn fmov(&mut self, d: u32, s: u32) {
        if d != s {
            self.e(0x1e60_4000 | s << 5 | d);
        }
    }
    fn int(&mut self, d: u32, x: i64) {
        let u = x as u64;
        if let (true, Some(b)) = (u >> 16 != 0 && !u >> 16 != 0, bitmask(u)) {
            return self.e(0xb200_0000 | b | ZR << 5 | d);
        }
        let parts = [0, 16, 32, 48].map(|s| (u >> s) as u32 & 0xffff);
        let neg = parts.iter().filter(|p| **p == 0xffff).count() > parts.iter().filter(|p| **p == 0).count();
        let skip = if neg { 0xffff } else { 0 };
        let mut first = true;
        for (i, p) in parts.into_iter().enumerate() {
            if p != skip {
                let h = (i as u32) << 21;
                self.e(match (first, neg) {
                    (true, true) => 0x9280_0000 | h | (!p & 0xffff) << 5 | d,
                    (true, false) => 0xd280_0000 | h | p << 5 | d,
                    _ => 0xf280_0000 | h | p << 5 | d,
                });
                first = false;
            }
        }
        if first {
            self.e(if neg { 0x9280_0000 } else { 0xd280_0000 } | d);
        }
    }
    // d = n + x; bez flag. Może zniszczyć S1, gdy stała jest duża.
    fn add_imm(&mut self, d: u32, n: u32, x: i64) {
        if x == 0 && d != SP && n != SP {
            return self.mov(d, n);
        }
        if let Some(i) = imm12(x) {
            self.e(0x9100_0000 | i | n << 5 | d);
        } else if let Some(i) = imm12(-x) {
            self.e(0xd100_0000 | i | n << 5 | d);
        } else if (0..0x1000000).contains(&x) {
            self.add_imm(d, n, x & !0xfff);
            self.add_imm(d, d, x & 0xfff);
        } else if (0..0x1000000).contains(&-x) {
            self.add_imm(d, n, -(-x & !0xfff));
            self.add_imm(d, d, -(-x & 0xfff));
        } else {
            self.int(S1, x);
            // Postać z rozszerzeniem: tylko w niej n może być sp.
            self.rrr(0x8b20_6000, d, n, S1);
        }
    }
    fn cmp_imm(&mut self, n: u32, x: i64, tmp: u32) {
        if let Some(i) = imm12(x) {
            self.e(0xf100_0000 | i | n << 5 | ZR);
        } else if let Some(i) = imm12(-x) {
            self.e(0xb100_0000 | i | n << 5 | ZR);
        } else {
            self.int(tmp, x);
            self.rrr(0xeb00_0000, ZR, n, tmp);
        }
    }
    // Odczyt albo zapis 1, 4, 8 bajtów (Float: 8) lub 16 bajtów (size 4). `op` to para: postać z
    // przesunięciem skalowanym i postać bez skalowania.
    fn mem(&mut self, op: (u32, u32), scale: u32, t: u32, base: u32, off: i64, tmp: u32) {
        let step = 1i64 << scale;
        if off >= 0 && off % step == 0 && off / step < 4096 {
            self.e(op.0 | ((off / step) as u32) << 10 | base << 5 | t);
        } else if (-256..256).contains(&off) {
            self.e(op.1 | (off as u32 & 0x1ff) << 12 | base << 5 | t);
        } else {
            self.int(tmp, off);
            self.rrr(0x8b20_6000, tmp, base, tmp);
            self.e(op.0 | tmp << 5 | t);
        }
    }
    fn load(&mut self, s: Size, t: u32, base: u32, off: i64) {
        let (op, sc) = match s {
            Size::B => ((0x3940_0000, 0x3840_0000), 0),
            Size::W => ((0xb940_0000, 0xb840_0000), 2),
            Size::X => ((0xf940_0000, 0xf840_0000), 3),
            Size::D => ((0xfd40_0000, 0xfc40_0000), 3),
        };
        self.mem(op, sc, t, base, off, if s != Size::D && t != base { t } else { S1 });
    }
    fn store(&mut self, s: Size, t: u32, base: u32, off: i64) {
        let (op, sc) = match s {
            Size::B => ((0x3900_0000, 0x3800_0000), 0),
            Size::W => ((0xb900_0000, 0xb800_0000), 2),
            Size::X => ((0xf900_0000, 0xf800_0000), 3),
            Size::D => ((0xfd00_0000, 0xfc00_0000), 3),
        };
        self.mem(op, sc, t, base, off, if t == S1 { S2 } else { S1 });
    }
    fn copy(&mut self, d: (u32, i64), s: (u32, i64), n: u32) {
        let mut at = 0;
        while at < n as i64 {
            self.mem((0x3dc0_0000, 0x3cc0_0000), 4, 31, s.0, s.1 + at, S1);
            self.mem((0x3d80_0000, 0x3c80_0000), 4, 31, d.0, d.1 + at, S1);
            at += 16;
        }
    }
    fn rel(&mut self, r: Rel, s: Sym) {
        self.rels.push((self.w.len(), r, s));
    }
    fn bl(&mut self, s: Sym) {
        self.rel(Rel::Call, s);
        self.e(0x9400_0000);
    }
    fn page(&mut self, d: u32, s: Sym) {
        self.rel(Rel::Page, s);
        self.e(0x9000_0000 | d);
        self.e(0x9100_0000 | d << 5 | d);
    }

    // Procedury wspólne dla programu; na końcu kodu, i tylko te, które ktoś woła.
    pub fn thunks(&mut self, h: &Helps) {
        for t in [Thunk::Free, Thunk::FreeF, Thunk::Keep] {
            if !self.rels.iter().any(|r| r.2 == Sym::Thunk(t)) {
                continue;
            }
            self.thunks.insert(t, self.w.len());
            // x1 niesie błąd przez całe sprzątanie, więc Free je zachowuje.
            let from = if t == Thunk::Keep { 2 } else { 0 };
            let floats = t == Thunk::FreeF;
            let frame = if floats { 320 } else { 144 };
            self.add_imm(SP, SP, -frame);
            let pairs = |c: &mut Code, op: u32, fop: u32| {
                for (i, r) in (from..16).step_by(2).enumerate() {
                    c.e(op | (2 * i as u32) << 15 | (r + 1) << 10 | SP << 5 | r);
                }
                if floats {
                    for (i, r) in (0..8).chain(16..30).step_by(2).enumerate() {
                        c.e(fop | (18 + 2 * i as u32) << 15 | (r + 1) << 10 | SP << 5 | r);
                    }
                }
            };
            pairs(self, 0xa900_0000, 0x6d00_0000);
            self.store(Size::X, LR, SP, 128);
            match t {
                Thunk::Keep => self.e(0xd63f_0000 | S0 << 5),
                // Rodzaj w x17, adres w x16.
                _ => {
                    self.mov(0, S0);
                    self.mov(1, S1);
                    self.bl(Sym::Help(h.free));
                }
            }
            self.load(Size::X, LR, SP, 128);
            pairs(self, 0xa940_0000, 0x6d40_0000);
            self.add_imm(SP, SP, frame);
            self.e(0xd65f_03c0);
        }
    }

    // Dla sowa dump code.
    pub fn show(&self) -> String {
        let mut s: String = self.w.iter().map(|w| format!("{w:08x}\n")).collect();
        for (at, rel, sym) in &self.rels {
            let r = if *rel == Rel::Call { "call" } else { "page" };
            s.push_str(&format!("{at} {r} {sym:?}\n"));
        }
        let mut fns: Vec<_> = self.fns.iter().map(|(f, at)| (*at, format!("fn {f}"))).collect();
        fns.extend(self.thunks.iter().map(|(t, at)| (*at, format!("{t:?}"))));
        fns.sort();
        fns.iter().for_each(|(at, n)| s.push_str(&format!("{at} {n}\n")));
        s
    }
    pub fn fn_at(&self, f: u32) -> Option<usize> {
        self.fns.get(&f).map(|w| w * 4)
    }
    pub fn uses(&self) -> impl Iterator<Item = Sym> + '_ {
        self.rels.iter().map(|r| r.2)
    }

    // Wpisuje adresy. Kod leży od `base`, dane programu od `data`.
    pub fn link(&mut self, base: u64, data: u64, ones: u64, help: &dyn Fn(u32) -> u64) -> Result<(), String> {
        for (at, r, s) in &self.rels {
            let to = match s {
                Sym::Fn(f) => base + 4 * *self.fns.get(f).ok_or(tr("function without code", "funkcja bez kodu"))? as u64,
                Sym::Thunk(t) => base + 4 * self.thunks[t] as u64,
                Sym::Help(h) => help(*h),
                Sym::Data(o) => data + *o as u64,
                Sym::One(i) => ones + 16 * *i as u64,
            };
            let from = base + 4 * *at as u64;
            match r {
                Rel::Call => {
                    let d = (to as i64 - from as i64) >> 2;
                    if !(-(1 << 25)..1 << 25).contains(&d) {
                        return Err(tr("the program is larger than 128 MB", "program większy niż 128 MB").into());
                    }
                    self.w[*at] |= d as u32 & 0x3ff_ffff;
                }
                Rel::Page => {
                    let d = (to >> 12) as i64 - (from >> 12) as i64;
                    if !(-(1 << 20)..1 << 20).contains(&d) {
                        return Err(tr("the program data is too far from the code", "dane programu za daleko od kodu").into());
                    }
                    self.w[*at] |= (d as u32 & 3) << 29 | (d as u32 >> 2 & 0x7ffff) << 5;
                    self.w[*at + 1] |= (to as u32 & 0xfff) << 10;
                }
            }
        }
        Ok(())
    }
}

// ---------- przydział rejestrów ----------

#[derive(Clone, Copy, PartialEq, Debug)]
enum Loc {
    None,
    R(u32),
    // Numer miejsca w ramce, po 8 bajtów.
    Spill(u32),
}

impl Mem {
    fn reg(&self) -> Option<Reg> {
        if let Base::Reg(r) = self.base { Some(r) } else { None }
    }
}
fn op_reg(o: &Opnd) -> Option<Reg> {
    if let Opnd::R(r) = o { Some(*r) } else { None }
}

// Co instrukcja czyta i co zapisuje.
pub fn regs(i: &Ins, mut using: impl FnMut(Reg), mut def: impl FnMut(Reg)) {
    use Ins::*;
    match i {
        Int(d, _) | Flt(d, _) | Data(d, _) | Code(d, _) | One(d, _) => def(*d),
        Mov(d, s) | FUn(_, d, s) | ToFloat(d, s) | Floor(d, s) => {
            using(*s);
            def(*d)
        }
        Bin(_, d, a, b) | Set(_, d, a, b) | MulChk(d, a, b, _) => {
            using(*a);
            op_reg(b).map(&mut using);
            def(*d)
        }
        Sel(_, d, a, b, x, y) => {
            using(*a);
            op_reg(b).map(&mut using);
            using(*x);
            y.map(&mut using);
            def(*d)
        }
        FBin(_, d, a, b) | FSet(_, d, a, b) | LoadX(_, d, a, b) => {
            using(*a);
            using(*b);
            def(*d)
        }
        Load(_, d, m) | Addr(d, m) => {
            m.reg().map(&mut using);
            def(*d)
        }
        Store(_, s, m) => {
            op_reg(s).map(&mut using);
            m.reg().map(&mut using);
        }
        Copy(a, b, _) => {
            a.reg().map(&mut using);
            b.reg().map(&mut using);
        }
        Call { args, ret, .. } => {
            args.iter().filter_map(op_reg).for_each(using);
            ret.map(def);
        }
        Chk(a, ..) | FChk(a, _) | Inc(a) | Drop(a, _) | Fail(a, _) => using(*a),
        Trap(_, a, b, why, _) => {
            using(*a);
            op_reg(b).map(&mut using);
            match why {
                Why::Int(x) | Why::Rem(x) => using(*x),
                Why::At(x, y) => {
                    using(*x);
                    using(*y)
                }
                _ => {}
            }
        }
        DropM(m, _) => {
            m.reg().map(using);
        }
        Br(_, a, b, ..) => {
            using(*a);
            op_reg(b).map(&mut using);
        }
        FBr(_, a, b, ..) => {
            using(*a);
            using(*b)
        }
        Ret(r) => {
            r.map(using);
        }
        Jmp(_) => {}
    }
}
fn clean_of(i: &Ins) -> Option<CleanId> {
    use Ins::*;
    match i {
        Call { err, .. } => *err,
        Chk(_, _, _, c) | MulChk(_, _, _, c) | FChk(_, c) | Trap(.., c) | Fail(_, c) => Some(*c),
        _ => None,
    }
}
pub fn targets(i: &Ins) -> [Option<Label>; 2] {
    match i {
        Ins::Jmp(a) => [Some(*a), None],
        Ins::Br(.., a, b) | Ins::FBr(.., a, b) => [Some(*a), Some(*b)],
        _ => [None, None],
    }
}

struct Alloc {
    loc: Vec<Loc>,
    spills: u32,
    // Używane rejestry, które wołana funkcja musi zachować.
    saved: Vec<u32>,
    fsaved: Vec<u32>,
    calls: bool,
    // Czy wartości Float bywają w rejestrach, które niszczy wołanie.
    floats: bool,
}

fn alloc(f: &Func) -> Alloc {
    let n = f.regs.len();
    let nb = f.blocks.len();
    let cleans = |c: Option<CleanId>, go: &mut dyn FnMut(Reg)| {
        let mut c = c.unwrap_or(DONE);
        while c != DONE {
            let x = &f.cleans[c as usize];
            match x.what {
                Held::R(r) | Held::M(Mem { base: Base::Reg(r), .. }) => go(r),
                _ => {}
            }
            c = x.next;
        }
    };
    // Większość wartości żyje w jednym bloku. Między blokami trzeba śledzić tylko te, które jakiś blok czyta,
    // zanim je zapisze; `wide` to ich numery, `nth` – numer w zbiorach.
    let (mut nth, mut wide, mut set_in) = (vec![u32::MAX; n], vec![], vec![u32::MAX; n]);
    for &b in &f.order {
        for i in &f.blocks[b as usize].ins {
            let mut u = |r: Reg| {
                if set_in[r as usize] != b && nth[r as usize] == u32::MAX {
                    nth[r as usize] = wide.len() as u32;
                    wide.push(r);
                }
            };
            cleans(clean_of(i), &mut u);
            let mut d = None;
            regs(i, u, |r| d = Some(r));
            if let Some(d) = d {
                set_in[d as usize] = b;
            }
        }
    }
    let words = wide.len().div_ceil(64);
    // Zbiory: czytane przed zapisem i zapisywane w bloku, potem żywe na wejściu i wyjściu.
    let (mut uses, mut defs) = (vec![0u64; nb * words], vec![0u64; nb * words]);
    for &b in &f.order {
        let at = b as usize * words;
        for i in &f.blocks[b as usize].ins {
            let mut u = |r: Reg| {
                let k = nth[r as usize];
                if k == u32::MAX {
                    return;
                }
                let (w, m) = (at + k as usize / 64, 1u64 << (k % 64));
                if defs[w] & m == 0 {
                    uses[w] |= m;
                }
            };
            cleans(clean_of(i), &mut u);
            let mut d = None;
            regs(i, u, |r| d = Some(nth[r as usize]));
            if let Some(d) = d.filter(|d| *d != u32::MAX) {
                defs[at + d as usize / 64] |= 1 << (d % 64);
            }
        }
    }
    let mut live_in = uses.clone();
    let mut live_out = vec![0u64; nb * words];
    loop {
        let mut again = false;
        for &b in f.order.iter().rev() {
            let at = b as usize * words;
            let Some(last) = f.blocks[b as usize].ins.last() else { continue };
            for t in targets(last).into_iter().flatten() {
                for w in 0..words {
                    let out = live_out[at + w] | live_in[t as usize * words + w];
                    if out != live_out[at + w] {
                        live_out[at + w] = out;
                        live_in[at + w] |= out & !defs[at + w];
                        again = true;
                    }
                }
            }
        }
        if !again {
            break;
        }
    }

    // Odcinki życia. Instrukcja k ma miejsca 2k (odczyt) i 2k+1 (zapis).
    let (mut from, mut to, mut weight) = (vec![u32::MAX; n], vec![0u32; n], vec![0f32; n]);
    let mut calls: Vec<u32> = vec![];
    let mut hint: Vec<Option<u32>> = vec![None; n];
    let mut pos = 2u32;
    for (k, &p) in f.params.iter().enumerate() {
        from[p as usize] = 1;
        to[p as usize] = 1;
        let nth = f.params[..k].iter().filter(|q| f.regs[**q as usize] == f.regs[p as usize]).count() as u32;
        hint[p as usize] = Some(nth);
    }
    let mut same: Vec<(Reg, Reg)> = vec![];
    for &b in &f.order {
        let blk = &f.blocks[b as usize];
        let at = b as usize * words;
        let start = pos;
        let w = 8f32.powi(blk.depth.min(8) as i32);
        for i in &blk.ins {
            let mut touch = |r: Reg, p: u32, w: f32| {
                let r = r as usize;
                from[r] = from[r].min(p);
                to[r] = to[r].max(p);
                weight[r] += w;
            };
            // Sprzątanie jest po wołaniu, więc jego rejestry muszą je przeżyć.
            cleans(clean_of(i), &mut |r| touch(r, pos + 1, 0.0));
            let mut ds = None;
            regs(i, |r| touch(r, pos, w), |r| ds = Some(r));
            if let Some(d) = ds {
                touch(d, pos + 1, w);
            }
            match i {
                Ins::Call { args, ret, .. } => {
                    calls.push(pos);
                    let mut k = [0, 0];
                    for a in args {
                        let c = op_reg(a).map_or(Class::Int, |r| f.regs[r as usize]);
                        if let Some(r) = op_reg(a) {
                            hint[r as usize].get_or_insert(k[c as usize]);
                        }
                        k[c as usize] += 1;
                    }
                    if let Some(r) = ret {
                        hint[*r as usize].get_or_insert(0);
                    }
                }
                Ins::Ret(Some(r)) => {
                    hint[*r as usize].get_or_insert(0);
                }
                Ins::Mov(d, s) => same.push((*d, *s)),
                _ => {}
            }
            pos += 2;
        }
        for w in 0..words {
            for (set, p) in [(live_in[at + w], start), (live_out[at + w], pos)] {
                let mut s = set;
                while s != 0 {
                    let r = wide[w * 64 + s.trailing_zeros() as usize] as usize;
                    from[r] = from[r].min(p);
                    to[r] = to[r].max(p);
                    s &= s - 1;
                }
            }
        }
    }

    let mut order: Vec<u32> = (0..n as u32).filter(|r| from[*r as usize] != u32::MAX).collect();
    // Sortowanie stabilne, żeby wynik nie zależał od wersji biblioteki Rusta.
    order.sort_by_key(|r| from[*r as usize]);
    let mut friend: HashMap<Reg, Reg> = HashMap::new();
    for (d, s) in same {
        friend.insert(d, s);
        friend.entry(s).or_insert(d);
    }
    let mut out = Alloc { loc: vec![Loc::None; n], spills: 0, saved: vec![], fsaved: vec![], calls: !calls.is_empty(), floats: false };
    // Zajęte rejestry (bity) i wartości, które je trzymają.
    let mut used = [0u32; 2];
    let mut active: Vec<u32> = vec![];
    let mut free_spills: Vec<u32> = vec![];
    let mut spilled: Vec<(u32, u32)> = vec![];
    for r in order {
        let (ru, cl) = (r as usize, f.regs[r as usize] as usize);
        let (a, b) = (from[ru], to[ru]);
        active.retain(|&x| {
            let keep = to[x as usize] > a;
            if let (false, Loc::R(p)) = (keep, out.loc[x as usize]) {
                used[f.regs[x as usize] as usize] &= !(1 << p);
            }
            keep
        });
        spilled.retain(|&(x, s)| {
            let keep = to[x as usize] > a;
            if !keep {
                free_spills.push(s);
            }
            keep
        });
        // Wołanie w środku życia: tylko rejestry, które wołana funkcja zachowuje.
        let k = calls.partition_point(|c| *c < a);
        let crosses = k < calls.len() && calls[k] < b;
        let pool: &[u32] = match (cl, crosses) {
            (0, false) => &INTS,
            (0, true) => &INTS[INT_FREE..],
            (_, false) => &FLOATS,
            (_, true) => &FLOATS[FLOAT_FREE..],
        };
        let free = |p: u32| used[cl] >> p & 1 == 0;
        let near = friend.get(&r).and_then(|x| if let Loc::R(p) = out.loc[*x as usize] { Some(p) } else { None });
        let want = [near, hint[ru], friend.get(&r).and_then(|x| hint[*x as usize])];
        let pick = want.into_iter().flatten().find(|p| pool.contains(p) && free(*p)).or_else(|| pool.iter().copied().find(|p| free(*p)));
        let pick = pick.or_else(|| {
            let cost = |x: u32| weight[x as usize] / (to[x as usize] - from[x as usize] + 1) as f32;
            let v = active
                .iter()
                .copied()
                .filter(|x| f.regs[*x as usize] as usize == cl && matches!(out.loc[*x as usize], Loc::R(p) if pool.contains(&p)))
                .min_by(|x, y| cost(*x).total_cmp(&cost(*y)))?;
            if cost(v) >= cost(r) {
                return None;
            }
            let Loc::R(p) = out.loc[v as usize] else { return None };
            // Wartość wyrzucona do ramki leży tam przez całe swoje życie, więc miejsce musi być nowe.
            out.loc[v as usize] = Loc::Spill(out.spills);
            out.spills += 1;
            active.retain(|x| *x != v);
            Some(p)
        });
        match pick {
            Some(p) => {
                out.loc[ru] = Loc::R(p);
                used[cl] |= 1 << p;
                active.push(r);
                if cl == 0 && p >= 19 && !out.saved.contains(&p) {
                    out.saved.push(p);
                } else if cl == 1 && (8..16).contains(&p) && !out.fsaved.contains(&p) {
                    out.fsaved.push(p);
                }
                out.floats |= cl == 1 && !(8..16).contains(&p);
            }
            None => {
                let s = free_spills.pop().unwrap_or_else(|| {
                    out.spills += 1;
                    out.spills - 1
                });
                out.loc[ru] = Loc::Spill(s);
                spilled.push((r, s));
            }
        }
    }
    out
}

// ---------- zapis funkcji ----------

struct Emit<'a> {
    c: &'a mut Code,
    f: &'a Func,
    a: Alloc,
    h: &'a Helps,
    slots: Vec<i64>,
    spill_at: i64,
    frame: i64,
    blocks: Vec<usize>,
    // Skoki do bloków: miejsce i cel.
    jumps: Vec<(usize, Label)>,
    // Zimny kod po funkcji: skąd skok i co zrobić.
    cold: Vec<(usize, Cold)>,
    clean_at: HashMap<CleanId, usize>,
    clean_jumps: Vec<(usize, CleanId)>,
    far: bool,
    // Co porównał poprzedni wybór: kilka wyborów z tym samym warunkiem porównuje raz.
    flags: Option<(Reg, Opnd)>,
    short: bool,
}
#[derive(Clone, Copy)]
enum Cold {
    Err(Why, CleanId),
    Clean(CleanId),
    // Zwolnienie i powrót: adres w S0.
    Free(u32),
}

pub fn function(c: &mut Code, id: u32, f: &Func, h: &Helps) {
    let a = alloc(f);
    let mut at = 0;
    let slots: Vec<i64> = f
        .slots
        .iter()
        .map(|s| {
            at += *s as i64;
            at - *s as i64
        })
        .collect();
    let spill_at = at;
    at = (at + 8 * a.spills as i64 + 15) & !15;
    let regs = (a.saved.len().next_multiple_of(2) + a.fsaved.len().next_multiple_of(2)) as i64 * 8;
    let calls = a.calls || !f.slots.is_empty() || f.blocks.iter().any(|b| b.ins.iter().any(|i| matches!(i, Ins::Drop(..) | Ins::DropM(..)) || clean_of(i).is_some()));
    let frame = if calls || at + regs > 0 { at + regs + 16 } else { 0 };
    c.fns.insert(id, c.w.len());
    let (start, rels) = (c.w.len(), c.rels.len());
    let mut e = Emit {
        c,
        f,
        a,
        h,
        slots,
        spill_at,
        frame,
        blocks: vec![usize::MAX; f.blocks.len()],
        jumps: vec![],
        cold: vec![],
        clean_at: HashMap::new(),
        clean_jumps: vec![],
        far: false,
        flags: None,
        short: false,
    };
    e.go();
    if e.short {
        e.c.w.truncate(start);
        e.c.rels.truncate(rels);
        e.far = true;
        e.blocks.iter_mut().for_each(|b| *b = usize::MAX);
        e.cold.clear();
        e.clean_at.clear();
        e.go();
    }
}

impl Emit<'_> {
    fn go(&mut self) {
        let f = self.f;
        self.early();
        self.edge(true);
        self.params();
        for (k, &b) in f.order.iter().enumerate() {
            self.blocks[b as usize] = self.c.w.len();
            let next = f.order.get(k + 1).copied();
            self.flags = None;
            let ins = &f.blocks[b as usize].ins;
            let mut i = 0;
            while i < ins.len() {
                self.ins(&ins[i], next);
                i += 1;
            }
        }
        let mut k = 0;
        while k < self.cold.len() {
            let (from, what) = self.cold[k];
            self.patch(from, self.c.w.len());
            match what {
                Cold::Err(why, clean) => self.error(why, clean),
                Cold::Clean(id) => self.clean(id),
                Cold::Free(rep) => {
                    self.c.int(S1, rep as i64);
                    let t = if self.a.floats { Thunk::FreeF } else { Thunk::Free };
                    self.c.bl(Sym::Thunk(t));
                    let at = self.c.w.len();
                    self.c.e(0x1400_0000);
                    // Przy zwolnionym bloku także za zapis licznika.
                    self.patch(at, if rep & FREE_PTR == 0 { from + 1 } else { from + 2 });
                }
            }
            k += 1;
        }
        for (at, l) in std::mem::take(&mut self.jumps) {
            self.patch(at, self.blocks[l as usize]);
        }
        for (at, l) in std::mem::take(&mut self.clean_jumps) {
            self.patch(at, self.clean_at[&l]);
        }
    }
    // Wpisuje odległość skoku w instrukcję pod `at`.
    fn patch(&mut self, at: usize, to: usize) {
        let d = to as i64 - at as i64;
        if self.c.w[at] >> 26 != 5 && !(-(1 << 18)..1 << 18).contains(&d) {
            self.short = true;
        }
        let w = &mut self.c.w[at];
        *w |= if *w >> 26 == 5 { d as u32 & 0x3ff_ffff } else { (d as u32 & 0x7ffff) << 5 };
    }
    // Początek i koniec funkcji: ramka i zachowane rejestry.
    fn edge(&mut self, enter: bool) {
        if self.frame == 0 {
            return;
        }
        let (x, d) = if enter { (0xa900_0000, 0x6d00_0000) } else { (0xa940_0000, 0x6d40_0000) };
        let small = self.frame <= 496;
        let top = self.frame - 16;
        if enter {
            self.c.add_imm(SP, SP, -self.frame);
        }
        // Rejestry leżą tuż pod szczytem ramki; przy dużej ramce adres idzie przez S0.
        let (base, at) = if small { (SP, 0) } else { (S0, self.frame - 256) };
        if !small {
            self.c.add_imm(S0, SP, at);
        }
        let pair = |c: &mut Code, op: u32, a: u32, b: u32, off: i64| {
            c.e(op | (((off - at) / 8) as u32 & 0x7f) << 15 | b << 10 | base << 5 | a);
        };
        let mut off = top;
        pair(self.c, x, FP, LR, off);
        for (op, zero, v) in [(x, ZR, &self.a.saved), (d, 31, &self.a.fsaved)] {
            for p in v.chunks(2) {
                off -= 16;
                pair(self.c, op, p[0], p.get(1).copied().unwrap_or(zero), off);
            }
        }
        if enter {
            self.c.add_imm(FP, SP, top);
        } else {
            self.c.add_imm(SP, SP, self.frame);
        }
    }

    fn slot(&self, m: &Mem) -> (u32, i64) {
        match m.base {
            Base::Slot(s) => (SP, self.slots[s as usize] + m.off as i64),
            Base::Reg(_) => unreachable!(),
        }
    }
    // Rejestr bazowy i przesunięcie; wskaźnik z ramki trafia do `tmp`.
    fn place(&mut self, m: &Mem, tmp: u32) -> (u32, i64) {
        match m.base {
            Base::Reg(r) => (self.get(r, tmp), m.off as i64),
            _ => self.slot(m),
        }
    }
    fn get(&mut self, r: Reg, tmp: u32) -> u32 {
        match self.a.loc[r as usize] {
            Loc::R(p) => p,
            Loc::Spill(s) => {
                self.c.load(Size::X, tmp, SP, self.spill_at + 8 * s as i64);
                tmp
            }
            Loc::None => ZR,
        }
    }
    fn getf(&mut self, r: Reg, tmp: u32) -> u32 {
        match self.a.loc[r as usize] {
            Loc::R(p) => p,
            Loc::Spill(s) => {
                self.c.load(Size::D, tmp, SP, self.spill_at + 8 * s as i64);
                tmp
            }
            Loc::None => tmp,
        }
    }
    // Rejestr na wynik; po zapisie trzeba zawołać put.
    fn dst(&self, r: Reg, tmp: u32) -> u32 {
        if let Loc::R(p) = self.a.loc[r as usize] { p } else { tmp }
    }
    fn put(&mut self, r: Reg, p: u32) {
        if let Loc::Spill(s) = self.a.loc[r as usize] {
            let size = if self.f.regs[r as usize] == Class::Float { Size::D } else { Size::X };
            self.c.store(size, p, SP, self.spill_at + 8 * s as i64);
        }
    }
    fn opnd(&mut self, o: Opnd, tmp: u32) -> u32 {
        match o {
            Opnd::R(r) => self.get(r, tmp),
            Opnd::I(0) => ZR,
            Opnd::I(x) => {
                self.c.int(tmp, x);
                tmp
            }
        }
    }

    // Równoczesne przepisanie rejestrów; cykl rozcina rejestr roboczy.
    fn shuffle(&mut self, mut v: Vec<(u32, u32)>, float: bool) {
        let tmp = if float { 31 } else { S0 };
        v.retain(|(d, s)| d != s);
        while !v.is_empty() {
            if let Some(k) = (0..v.len()).find(|&k| !v.iter().any(|(_, s)| *s == v[k].0)) {
                let (d, s) = v.swap_remove(k);
                if float { self.c.fmov(d, s) } else { self.c.mov(d, s) }
            } else {
                let s = v[0].1;
                if float { self.c.fmov(tmp, s) } else { self.c.mov(tmp, s) }
                for m in v.iter_mut().filter(|m| m.1 == s) {
                    m.1 = tmp;
                }
            }
        }
    }
    // Wyniki znane, zanim powstanie ramka. Parametry leżą jeszcze w rejestrach, w których przyszły.
    fn early(&mut self) {
        let f = self.f;
        let from = |r: Reg| f.params.iter().take_while(|p| **p != r).filter(|p| f.regs[**p as usize] == Class::Int).count() as u32;
        for &(cc, a, b, v) in &f.early {
            match b {
                Opnd::I(x) => self.c.cmp_imm(from(a), x, S1),
                Opnd::R(r) => self.c.rrr(0xeb00_0000, ZR, from(a), from(r)),
            }
            let skip = self.c.w.len();
            self.c.e(0x5400_0000 | cc.not() as u32);
            match v {
                Opnd::I(x) => self.c.int(0, x),
                Opnd::R(r) => self.c.mov(0, from(r)),
            }
            self.c.int(1, 0);
            self.c.e(0xd65f_03c0);
            self.patch(skip, self.c.w.len());
        }
    }
    fn params(&mut self) {
        let (mut v, mut n) = ([vec![], vec![]], [0u32, 0]);
        for &p in &self.f.params {
            let c = self.f.regs[p as usize] as usize;
            let from = n[c];
            n[c] += 1;
            assert!(from < 8, "za dużo parametrów");
            match self.a.loc[p as usize] {
                Loc::R(r) => v[c].push((r, from)),
                Loc::Spill(_) => self.put(p, from),
                Loc::None => {}
            }
        }
        let [i, f] = v;
        self.shuffle(i, false);
        self.shuffle(f, true);
    }
    fn args(&mut self, args: &[Opnd]) {
        let (mut v, mut n) = ([vec![], vec![]], [0u32, 0]);
        let mut late = vec![];
        for a in args {
            let c = op_reg(a).map_or(0, |r| self.f.regs[r as usize] as usize);
            let to = n[c];
            n[c] += 1;
            assert!(to < 8, "za dużo argumentów");
            match a {
                Opnd::R(r) => match self.a.loc[*r as usize] {
                    Loc::R(p) => v[c].push((to, p)),
                    _ => late.push((c, to, *a)),
                },
                _ => late.push((c, to, *a)),
            }
        }
        let [i, f] = v;
        self.shuffle(i, false);
        self.shuffle(f, true);
        for (c, to, a) in late {
            match a {
                Opnd::I(x) => self.c.int(to, x),
                Opnd::R(r) if c == 1 => {
                    self.getf(r, to);
                }
                Opnd::R(r) => {
                    self.get(r, to);
                }
            }
        }
    }

    fn jump(&mut self, to: Label, next: Option<Label>) {
        if Some(to) != next {
            self.jumps.push((self.c.w.len(), to));
            self.c.e(0x1400_0000);
        }
    }
    fn branch(&mut self, cc: Cc, t: Label, e: Label, next: Option<Label>) {
        let (cc, t, e) = if Some(t) == next { (cc.not(), e, t) } else { (cc, t, e) };
        if self.far {
            self.c.e(0x5400_0000 | 2 << 5 | cc.not() as u32);
            self.jumps.push((self.c.w.len(), t));
            self.c.e(0x1400_0000);
        } else {
            self.jumps.push((self.c.w.len(), t));
            self.c.e(0x5400_0000 | cc as u32);
        }
        self.jump(e, next);
    }
    fn trap(&mut self, cc: Cc, what: Cold) {
        if self.far {
            self.c.e(0x5400_0000 | 2 << 5 | cc.not() as u32);
            self.cold.push((self.c.w.len(), what));
            self.c.e(0x1400_0000);
        } else {
            self.cold.push((self.c.w.len(), what));
            self.c.e(0x5400_0000 | cc as u32);
        }
    }
    fn cmp(&mut self, a: Reg, b: Opnd) {
        let a = self.get(a, S0);
        match b {
            Opnd::I(x) => self.c.cmp_imm(a, x, S1),
            Opnd::R(r) => {
                let b = self.get(r, S1);
                self.c.rrr(0xeb00_0000, ZR, a, b);
            }
        }
    }
    fn fcmp(&mut self, a: Reg, b: Reg) {
        let (a, b) = (self.getf(a, 30), self.getf(b, 31));
        self.c.e(0x1e60_2000 | b << 16 | a << 5);
    }

    fn ins(&mut self, i: &Ins, next: Option<Label>) {
        let had = self.flags.take();
        match *i {
            Ins::Int(d, x) => {
                let p = self.dst(d, S0);
                self.c.int(p, x);
                self.put(d, p);
            }
            Ins::Flt(d, x) => {
                let p = self.dst(d, 31);
                if x.to_bits() == 0 {
                    self.c.e(0x9e67_0000 | ZR << 5 | p);
                } else {
                    self.c.int(S0, x.to_bits() as i64);
                    self.c.e(0x9e67_0000 | S0 << 5 | p);
                }
                self.put(d, p);
            }
            Ins::Mov(d, s) => {
                if self.f.regs[d as usize] == Class::Float {
                    let p = self.dst(d, 31);
                    let q = self.getf(s, p);
                    self.c.fmov(p, q);
                    self.put(d, p);
                } else {
                    let p = self.dst(d, S0);
                    let q = self.get(s, p);
                    self.c.mov(p, q);
                    self.put(d, p);
                }
            }
            Ins::Bin(op, d, a, b) => {
                let n = self.get(a, S0);
                let p = self.dst(d, S0);
                self.alu(op, p, n, b);
                self.put(d, p);
            }
            Ins::FBin(op, d, a, b) => {
                let (n, m, p) = (self.getf(a, 30), self.getf(b, 31), self.dst(d, 31));
                let op = match op {
                    Fop::Add => 0x1e60_2800,
                    Fop::Sub => 0x1e60_3800,
                    Fop::Mul => 0x1e60_0800,
                    Fop::Div => 0x1e60_1800,
                };
                self.c.rrr(op, p, n, m);
                self.put(d, p);
            }
            Ins::FUn(op, d, a) => {
                let (n, p) = (self.getf(a, 30), self.dst(d, 31));
                let op = match op {
                    Fun::Sqrt => 0x1e61_c000,
                    Fun::Abs => 0x1e60_c000,
                };
                self.c.e(op | n << 5 | p);
                self.put(d, p);
            }
            Ins::ToFloat(d, a) => {
                let (n, p) = (self.get(a, S0), self.dst(d, 31));
                self.c.e(0x9e62_0000 | n << 5 | p);
                self.put(d, p);
            }
            Ins::Floor(d, a) => {
                let (n, p) = (self.getf(a, 30), self.dst(d, S0));
                self.c.e(0x9e70_0000 | n << 5 | p);
                self.put(d, p);
            }
            Ins::Load(s, d, ref m) => {
                let (b, o) = self.place(m, S0);
                let p = self.dst(d, if s == Size::D { 31 } else { S0 });
                self.c.load(s, p, b, o);
                self.put(d, p);
            }
            Ins::Store(s, x, ref m) => {
                let v = match x {
                    Opnd::R(r) if s == Size::D => self.getf(r, 31),
                    x => self.opnd(x, S2),
                };
                let (b, o) = self.place(m, S0);
                self.c.store(s, v, b, o);
            }
            Ins::LoadX(s, d, a, x) => {
                let (b, x) = (self.get(a, S0), self.get(x, S1));
                let p = self.dst(d, if s == Size::D { 31 } else { S0 });
                let op = match s {
                    Size::B => 0x3860_6800,
                    Size::W => 0xb860_7800,
                    Size::X => 0xf860_7800,
                    Size::D => 0xfc60_7800,
                };
                self.c.rrr(op, p, b, x);
                self.put(d, p);
            }
            Ins::Addr(d, ref m) => {
                let (b, o) = self.place(m, S0);
                let p = self.dst(d, S0);
                self.c.add_imm(p, b, o);
                self.put(d, p);
            }
            Ins::Data(d, at) => {
                let p = self.dst(d, S0);
                self.c.page(p, Sym::Data(at));
                self.put(d, p);
            }
            Ins::One(d, i) => {
                let p = self.dst(d, S0);
                self.c.page(p, Sym::One(i));
                self.put(d, p);
            }
            Ins::Code(d, f) => {
                let p = self.dst(d, S0);
                self.c.page(p, Sym::Fn(f));
                self.put(d, p);
            }
            Ins::Copy(ref d, ref s, n) => {
                let (s, d) = (self.place(s, S0), self.place(d, S2));
                self.c.copy(d, s, n);
            }
            Ins::Set(cc, d, a, b) => {
                self.cmp(a, b);
                let p = self.dst(d, S0);
                self.c.e(0x9a9f_07e0 | (cc.not() as u32) << 12 | p);
                self.put(d, p);
            }
            Ins::Sel(cc, d, a, b, x, y) => {
                if had != Some((a, b)) {
                    self.cmp(a, b);
                }
                let (x, y) = (self.get(x, S0), y.map_or(ZR, |y| self.get(y, S1)));
                let p = self.dst(d, S0);
                self.c.e(0x9a80_0000 | y << 16 | (cc as u32) << 12 | x << 5 | p);
                self.put(d, p);
                if d != a && b != Opnd::R(d) {
                    self.flags = Some((a, b));
                }
            }
            Ins::FSet(cc, d, a, b) => {
                self.fcmp(a, b);
                let p = self.dst(d, S0);
                self.c.e(0x9a9f_07e0 | (cc.not() as u32) << 12 | p);
                self.put(d, p);
            }
            Ins::Call { f, ref args, ret, err } => {
                self.args(args);
                self.c.bl(match f {
                    Target::Fn(f) => Sym::Fn(f),
                    Target::Help(h) => Sym::Help(h),
                });
                if let Some(c) = err {
                    if self.far {
                        self.c.e(0xb400_0001 | 2 << 5);
                        self.cold.push((self.c.w.len(), Cold::Clean(c)));
                        self.c.e(0x1400_0000);
                    } else {
                        self.cold.push((self.c.w.len(), Cold::Clean(c)));
                        self.c.e(0xb500_0001);
                    }
                }
                if let Some(r) = ret {
                    match (self.a.loc[r as usize], self.f.regs[r as usize]) {
                        (Loc::R(p), Class::Int) => self.c.mov(p, 0),
                        (Loc::R(p), Class::Float) => self.c.fmov(p, 0),
                        _ => self.put(r, 0),
                    }
                }
            }
            Ins::Chk(a, lo, hi, c) => {
                let r = self.get(a, S0);
                let cc = match (lo, hi) {
                    (true, true) => {
                        self.c.rrr(0xeb00_0000, ZR, r, KMAX);
                        // ccmn r, KMAX, #8, le
                        self.c.e(0xba40_0000 | KMAX << 16 | (Cc::Le as u32) << 12 | r << 5 | 8);
                        Cc::Lt
                    }
                    (true, false) => {
                        self.c.rrr(0xab00_0000, ZR, r, KMAX);
                        Cc::Lt
                    }
                    (false, true) => {
                        self.c.rrr(0xeb00_0000, ZR, r, KMAX);
                        Cc::Gt
                    }
                    (false, false) => return,
                };
                self.trap(cc, Cold::Err(Why::Int(a), c));
            }
            Ins::MulChk(d, a, b, c) => {
                let n = self.get(a, S0);
                let m = self.opnd(b, S1);
                let p = self.dst(d, S2);
                // Wynik najpierw obok: d może być jednym z czynników, a sprzątanie może ich potrzebować.
                self.c.rrr(0x9b00_7c00, S2, n, m);
                self.c.rrr(0x9b40_7c00, S1, n, m);
                // cmp S1, S2, asr #63
                self.c.e(0xeb80_0000 | S2 << 16 | 63 << 10 | S1 << 5 | ZR);
                self.trap(Cc::Ne, Cold::Err(Why::Mul, c));
                self.c.mov(p, S2);
                self.put(d, p);
            }
            Ins::FChk(a, c) => {
                let r = self.getf(a, 30);
                self.c.e(0x1e60_c000 | r << 5 | 31);
                self.c.e(0x1e60_2000 | FINF << 16 | 31 << 5);
                self.trap(Cc::Pl, Cold::Err(Why::Fin, c));
            }
            Ins::Trap(cc, a, b, why, c) => {
                self.cmp(a, b);
                self.trap(cc, Cold::Err(why, c));
            }
            Ins::Inc(a) => {
                let r = self.get(a, S0);
                self.c.load(Size::X, S1, r, 0);
                self.c.add_imm(S1, S1, 1);
                self.c.store(Size::X, S1, r, 0);
            }
            Ins::Drop(a, rep) => {
                let r = self.get(a, S0);
                self.c.mov(S0, r);
                self.unref(rep);
            }
            Ins::DropM(ref m, rep) => {
                let (b, o) = self.place(m, S0);
                match rep {
                    REP_STR => {
                        self.c.load(Size::B, S1, b, o + 15);
                        self.c.add_imm(S0, b, o);
                        self.c.cmp_imm(S1, TAG_BUF as i64, S2);
                        self.trap(Cc::Eq, Cold::Free(rep));
                    }
                    REP_DYN => {
                        self.c.load(Size::B, S1, b, o);
                        self.c.add_imm(S0, b, o);
                        self.c.cmp_imm(S1, FIRST_HELD as i64, S2);
                        self.trap(Cc::Hs, Cold::Free(rep));
                    }
                    _ => {
                        self.c.load(Size::X, S0, b, o);
                        self.unref(rep);
                    }
                }
            }
            Ins::Jmp(l) => self.jump(l, next),
            Ins::Br(cc, a, b, t, e) => {
                if let (Cc::Eq | Cc::Ne, Opnd::I(0)) = (cc, b) {
                    let r = self.get(a, S0);
                    let (cc, t, e) = if Some(t) == next { (cc.not(), e, t) } else { (cc, t, e) };
                    let op = |c: Cc| if c == Cc::Eq { 0xb400_0000u32 } else { 0xb500_0000 };
                    if self.far {
                        self.c.e(op(cc.not()) | 2 << 5 | r);
                        self.jumps.push((self.c.w.len(), t));
                        self.c.e(0x1400_0000);
                    } else {
                        self.jumps.push((self.c.w.len(), t));
                        self.c.e(op(cc) | r);
                    }
                    return self.jump(e, next);
                }
                self.cmp(a, b);
                self.branch(cc, t, e, next);
            }
            Ins::FBr(cc, a, b, t, e) => {
                self.fcmp(a, b);
                self.branch(cc, t, e, next);
            }
            Ins::Ret(r) => {
                if let Some(r) = r {
                    if self.f.regs[r as usize] == Class::Float {
                        let p = self.getf(r, 0);
                        self.c.fmov(0, p);
                    } else {
                        let p = self.get(r, 0);
                        self.c.mov(0, p);
                    }
                }
                self.edge(false);
                self.c.int(1, 0);
                self.c.e(0xd65f_03c0);
            }
            Ins::Fail(r, c) => {
                let p = self.get(r, 1);
                self.c.mov(1, p);
                self.clean(c);
            }
        }
    }

    // Wskaźnik w S0 oddaje referencję. Ostatnią oddaje runtime, który widzi wtedy licznik równy 1.
    fn unref(&mut self, rep: u32) {
        self.c.e(0xb400_0000 | S0);
        let skip = self.c.w.len() - 1;
        self.c.load(Size::X, S1, S0, 0);
        self.c.e(0xf100_0000 | 1 << 10 | S1 << 5 | S1);
        self.trap(Cc::Eq, Cold::Free(rep | FREE_PTR));
        self.c.store(Size::X, S1, S0, 0);
        self.patch(skip, self.c.w.len());
    }

    fn alu(&mut self, op: Alu, d: u32, n: u32, b: Opnd) {
        if let Opnd::I(x) = b {
            match op {
                Alu::Add => return self.c.add_imm(d, n, x),
                Alu::Sub => return self.c.add_imm(d, n, -x),
                Alu::And | Alu::Or | Alu::Xor => {
                    if let Some(m) = bitmask(x as u64) {
                        let op = match op {
                            Alu::And => 0x9200_0000,
                            Alu::Or => 0xb200_0000,
                            _ => 0xd200_0000,
                        };
                        return self.c.e(op | m | n << 5 | d);
                    }
                }
                Alu::Shl if x == 0 => return self.c.mov(d, n),
                Alu::Shl => return self.c.e(0xd340_0000 | (64 - x as u32) << 16 | (63 - x as u32) << 10 | n << 5 | d),
                Alu::Shr => return self.c.e(0x9340_0000 | (x as u32) << 16 | 63 << 10 | n << 5 | d),
                Alu::Mul if x > 0 && x & (x - 1) == 0 => return self.alu(Alu::Shl, d, n, Opnd::I(x.trailing_zeros() as i64)),
                // add d, n, n, lsl #k
                Alu::Mul if matches!(x, 3 | 5 | 9) => return self.c.e(0x8b00_0000 | n << 16 | (x - 1).trailing_zeros() << 10 | n << 5 | d),
                Alu::Div | Alu::Rem if x > 1 && x & (x - 1) == 0 => {
                    // Dzielenie przez potęgę dwójki zaokrągla w stronę zera: do ujemnej liczby trzeba dodać x-1.
                    let k = x.trailing_zeros();
                    // Dla dwójki to sam bit znaku.
                    let sign = if k == 1 { n } else { S2 };
                    if k > 1 {
                        self.c.e(0x9340_0000 | 63 << 16 | 63 << 10 | n << 5 | S2);
                    }
                    // add S2, n, sign, lsr #(64-k)
                    self.c.e(0x8b40_0000 | sign << 16 | (64 - k) << 10 | n << 5 | S2);
                    if op == Alu::Div {
                        return self.alu(Alu::Shr, d, S2, Opnd::I(k as i64));
                    }
                    let m = bitmask(!(x as u64 - 1)).unwrap();
                    self.c.e(0x9200_0000 | m | S2 << 5 | S2);
                    return self.c.rrr(0xcb00_0000, d, n, S2);
                }
                _ => {}
            }
        }
        let m = self.opnd(b, S1);
        let code = match op {
            Alu::Add => 0x8b00_0000,
            Alu::Sub => 0xcb00_0000,
            Alu::Mul => 0x9b00_7c00,
            Alu::And => 0x8a00_0000,
            Alu::Or => 0xaa00_0000,
            Alu::Xor => 0xca00_0000,
            Alu::Shl => 0x9ac0_2000,
            Alu::Shr => 0x9ac0_2800,
            Alu::Div => 0x9ac0_0c00,
            Alu::Rem => {
                self.c.rrr(0x9ac0_0c00, S2, n, m);
                // msub d, S2, m, n
                return self.c.e(0x9b00_8000 | m << 16 | n << 10 | S2 << 5 | d);
            }
        };
        self.c.rrr(code, d, n, m);
    }

    // ---------- błędy ----------

    fn keep_call(&mut self, h: u32) {
        self.c.page(S0, Sym::Help(h));
        self.c.bl(Sym::Thunk(Thunk::Keep));
        self.c.mov(1, 0);
    }
    fn error(&mut self, why: Why, clean: CleanId) {
        let h = *self.h;
        let f = match why {
            Why::Int(r) | Why::Rem(r) => {
                let p = self.get(r, S0);
                self.c.mov(S0, p);
                self.keep01();
                self.c.mov(0, S0);
                if let Why::Rem(_) = why { h.err_rem } else { h.err_int }
            }
            Why::At(i, n) => {
                let (i, n) = (self.get(i, S0), self.get(n, S1));
                self.c.mov(S0, i);
                self.c.mov(S1, n);
                self.keep01();
                self.c.mov(0, S0);
                self.c.mov(1, S1);
                h.err_at
            }
            Why::Mul => h.err_mul,
            Why::Fin => h.err_fin,
            Why::Div => h.err_div,
        };
        if !matches!(why, Why::Int(_) | Why::Rem(_) | Why::At(..)) {
            self.keep01();
        }
        self.keep_call(f);
        self.c.mov(S1, 1);
        // Z x0 i x1 mogły korzystać wartości do zwolnienia.
        self.c.e(0xa940_0000 | SP << 5 | 1 << 10);
        self.c.add_imm(SP, SP, 16);
        self.c.mov(ERR, S1);
        self.clean_err(clean);
    }
    fn keep01(&mut self) {
        self.c.e(0xa980_0000 | (126 << 15) | 1 << 10 | SP << 5);
    }
    // Błąd w x1 po wołaniu: rejestry niszczone przez wołanie nic już nie trzymają.
    fn clean(&mut self, id: CleanId) {
        self.c.mov(ERR, 1);
        self.clean_err(id);
    }
    // Zwolnienie wartości z listy i wyjście z funkcji z błędem z ERR.
    fn clean_err(&mut self, mut id: CleanId) {
        loop {
            if self.clean_at.contains_key(&id) {
                self.clean_jumps.push((self.c.w.len(), id));
                return self.c.e(0x1400_0000);
            }
            self.clean_at.insert(id, self.c.w.len());
            if id == DONE {
                self.c.mov(S1, ERR);
                self.edge(false);
                self.c.mov(1, S1);
                return self.c.e(0xd65f_03c0);
            }
            let x = self.f.cleans[id as usize];
            let mut rep = x.rep;
            match x.what {
                Held::R(r) => {
                    let p = self.get(r, S0);
                    self.c.mov(S0, p);
                    rep |= FREE_PTR | FREE_REF;
                }
                Held::M(m) => {
                    let (b, o) = self.place(&m, S0);
                    self.c.add_imm(S0, b, o);
                    rep |= FREE_REF;
                }
            }
            self.c.int(S1, rep as i64);
            self.c.bl(Sym::Thunk(Thunk::Free));
            id = x.next;
        }
    }
}
// Błąd w czasie sprzątania. d31 jest robocze, ale sprzątanie nie liczy na Float, więc błąd czeka w x29,
// który i tak wraca z ramki na końcu funkcji.
const ERR: u32 = FP;
// Cechy w argumencie rt_free: x0 to sam wskaźnik, a nie adres miejsca z wartością; trzeba oddać jedną
// referencję (a nie zwolnić wartość, której licznik już sprawdzono).
pub const FREE_PTR: u32 = 1 << 30;
pub const FREE_REF: u32 = 1 << 31;

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "C" {
        fn mmap(a: *mut u8, n: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8;
        fn mprotect(a: *mut u8, n: usize, prot: i32) -> i32;
        fn sys_icache_invalidate(a: *mut u8, n: usize);
    }
    const H: Helps = Helps { free: 0, err_int: 1, err_mul: 2, err_fin: 3, err_div: 4, err_at: 5, err_rem: 6 };
    extern "C" fn free(_: *mut u8, _: u32) {}
    extern "C" fn err() -> i64 {
        77
    }
    fn far(h: u32) -> u64 {
        if h == 0 { free as *const () as u64 } else { err as *const () as u64 }
    }
    #[repr(C)]
    #[derive(Debug, PartialEq)]
    struct Out(i64, i64);

    // Uruchamia funkcję 0 z x28 i d15 ustawionymi jak w programie.
    fn run(fs: &[Func], a: i64, b: i64) -> Out {
        let mut c = Code::default();
        // Wejście: x28 i d15 zachowane na stosie.
        c.w.extend([0xa9be_7bfd, 0xa901_3ffc & !0x7c00 | 31 << 10]);
        c.e(0x6d00_0000 | 0 << 15 | 14 << 10 | SP << 5 | 15 | 0x0080_0000 | (126 << 15));
        c.int(KMAX, (1 << 53) - 1);
        c.int(S0, f64::INFINITY.to_bits() as i64);
        c.e(0x9e67_0000 | S0 << 5 | 15);
        c.bl(Sym::Fn(0));
        c.e(0x6cc0_0000 | (2 << 15) | 14 << 10 | SP << 5 | 15);
        c.w.extend([0xa941_0000 | 31 << 10 | SP << 5 | 28, 0xa8c2_7bfd, 0xd65f_03c0]);
        for (i, f) in fs.iter().enumerate() {
            function(&mut c, i as u32, f, &H);
        }
        c.thunks(&H);
        // Dalekie funkcje przez skok pośredni.
        let stub = c.w.len();
        for h in 0..6 {
            c.int(S0, far(h) as i64);
            while (c.w.len() - stub) % 8 != 7 {
                c.e(0xd503_201f);
            }
            c.e(0xd61f_0000 | S0 << 5);
        }
        unsafe {
            let n = c.w.len() * 4;
            let p = mmap(std::ptr::null_mut(), n, 3, 0x1002, -1, 0);
            c.link(p as u64, 0, 0, &|h| p as u64 + 4 * (stub as u64 + 8 * h as u64)).unwrap();
            std::ptr::copy_nonoverlapping(c.w.as_ptr() as *const u8, p, n);
            assert_eq!(mprotect(p, n, 5), 0);
            sys_icache_invalidate(p, n);
            let f: extern "C" fn(i64, i64) -> Out = std::mem::transmute(p);
            f(a, b)
        }
    }
    fn func(params: u32, regs: Vec<Class>, blocks: Vec<Vec<Ins>>) -> Func {
        let order = (0..blocks.len() as u32).collect();
        let blocks = blocks.into_iter().map(|ins| Block { ins, depth: 0 }).collect();
        Func { name: "t".into(), params: (0..params).collect(), regs, slots: vec![], blocks, order, cleans: vec![], early: vec![] }
    }
    use Class::Int as I;
    use Opnd::{I as K, R};

    #[test]
    fn fib() {
        let call = |a, r| Ins::Call { f: Target::Fn(0), args: vec![R(a)], ret: Some(r), err: Some(DONE) };
        let f = func(1, vec![I; 6], vec![
            vec![Ins::Br(Cc::Lt, 0, K(2), 1, 2)],
            vec![Ins::Ret(Some(0))],
            vec![
                Ins::Bin(Alu::Sub, 1, 0, K(1)),
                call(1, 2),
                Ins::Bin(Alu::Sub, 3, 0, K(2)),
                call(3, 4),
                Ins::Bin(Alu::Add, 5, 2, R(4)),
                Ins::Chk(5, true, true, DONE),
                Ins::Ret(Some(5)),
            ],
        ]);
        assert_eq!(run(&[f], 30, 0), Out(832040, 0));
    }

    #[test]
    fn ranges() {
        let max = (1i64 << 53) - 1;
        let bin = |op, chk: bool| {
            let mut v = vec![if chk { Ins::MulChk(2, 0, R(1), DONE) } else { Ins::Bin(op, 2, 0, R(1)) }];
            v.extend([Ins::Chk(2, true, true, DONE), Ins::Ret(Some(2))]);
            func(2, vec![I; 3], vec![v])
        };
        let r = |f: Func, a, b| {
            let o = run(&[f], a, b);
            if o.1 == 0 { Some(o.0) } else { None }
        };
        for (a, b) in [(max, 0), (max, 1), (-max, 0), (-max, -1), (max, -max), (-max, 5), (max, max), (-max, -max)] {
            let ok = |x: i64| (-max..=max).contains(&x).then_some(x);
            assert_eq!(r(bin(Alu::Add, false), a, b), ok(a + b), "{a}+{b}");
            assert_eq!(r(bin(Alu::Sub, false), a, b), ok(a - b), "{a}-{b}");
            assert_eq!(r(bin(Alu::Mul, true), a, b), a.checked_mul(b).and_then(ok), "{a}*{b}");
        }
    }

    // Stałe w instrukcjach i wartości w ramce, gdy brakuje rejestrów.
    #[test]
    fn constants_and_spills() {
        for x in [0, 1, -1, 4095, 4096, 4097, -4096, -5000, 0xffffff, 0x1000000, -0x1000001, i64::MAX, i64::MIN, 0xff00ff00ff00ff, 0x5555_5555_5555_5555, 0xffff_0000_ffff, -65536, 255, 0x7ffe] {
            for (op, want) in [
                (Alu::Add, 1234i64.wrapping_add(x)),
                (Alu::Sub, 1234i64.wrapping_sub(x)),
                (Alu::And, 1234 & x),
                (Alu::Or, 1234 | x),
                (Alu::Xor, 1234 ^ x),
                (Alu::Mul, 1234i64.wrapping_mul(x)),
            ] {
                let f = func(1, vec![I; 2], vec![vec![Ins::Bin(op, 1, 0, K(x)), Ins::Ret(Some(1))]]);
                assert_eq!(run(&[f], 1234, 0).0, want, "{op:?} {x}");
            }
        }
        for a in [-17i64, -16, -1, 0, 1, 15, 16, 17, -(1 << 53) + 1] {
            for b in [2i64, 3, 16, 1 << 40, -3] {
                for op in [Alu::Div, Alu::Rem] {
                    let f = func(1, vec![I; 2], vec![vec![Ins::Bin(op, 1, 0, K(b)), Ins::Ret(Some(1))]]);
                    assert_eq!(run(&[f], a, 0).0, if op == Alu::Div { a / b } else { a % b }, "{op:?} {a} {b}");
                }
            }
        }
        let n = 60;
        let mut v: Vec<Ins> = (1..n).map(|i| Ins::Bin(Alu::Add, i, i - 1, K(i as i64))).collect();
        v.push(Ins::Int(n, 0));
        v.extend((0..n).map(|i| Ins::Bin(Alu::Add, n, n, R(i))));
        v.push(Ins::Ret(Some(n)));
        let (mut want, mut at) = (0, 5);
        for i in 0..n as i64 {
            at += i;
            want += at;
        }
        assert_eq!(run(&[func(1, vec![I; n as usize + 1], vec![v])], 5, 0).0, want);
    }
}
