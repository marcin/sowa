// Budowanie jednej funkcji w kodzie pośrednim: rejestry, miejsca w ramce, bloki i wartości do zwolnienia.

use super::ir::*;
use std::collections::HashMap;

// Wartość, którą funkcja musi zwolnić. Lista takich wartości jest znana w każdym miejscu funkcji, więc
// błąd zwalnia dokładnie to, co w tym miejscu żyje.
#[derive(Clone, Copy)]
struct Kept {
    tok: u32,
    what: Held,
    rep: u32,
    id: CleanId,
}

pub struct Gen {
    pub f: Func,
    cur: Label,
    // Czy kod w tym miejscu może się wykonać. Po `return` instrukcje są pomijane.
    pub open: bool,
    depth: u32,
    kept: Vec<Kept>,
    toks: u32,
    ids: HashMap<Clean, CleanId>,
    // Miejsca w ramce: wolne i zajęte przez wartości tymczasowe bieżącej instrukcji.
    free: Vec<u32>,
    temps: Vec<u32>,
    // Bloki, do których prowadzi jakiś skok.
    used: Vec<bool>,
    // Ile razy kod mógł zgłosić błąd.
    pub risks: u32,
    // W warunku typu: dokąd skacze działanie poza zakresem, gdy trzymanych wartości jest tyle, co na jego
    // początku. Resztę, razem z błędem, liczy tam runtime.
    pub soft: Option<(Label, usize)>,
}

#[derive(Clone)]
pub struct Saved(Vec<Kept>);

pub struct Mark {
    blocks: usize,
    order: usize,
    cur: Label,
    ins: usize,
    risks: u32,
    depth: u32,
}

impl Gen {
    pub fn new(name: &str) -> Gen {
        let f = Func { name: name.into(), params: vec![], regs: vec![], slots: vec![], blocks: vec![], order: vec![], cleans: vec![], early: vec![] };
        let mut g = Gen { f, cur: 0, open: true, depth: 0, kept: vec![], toks: 0, ids: HashMap::new(), free: vec![], temps: vec![], used: vec![], risks: 0, soft: None };
        let l = g.label();
        g.used[l as usize] = true;
        g.start(l);
        g
    }

    pub fn int(&mut self) -> Reg {
        self.f.regs.push(Class::Int);
        self.f.regs.len() as Reg - 1
    }
    pub fn float(&mut self) -> Reg {
        self.f.regs.push(Class::Float);
        self.f.regs.len() as Reg - 1
    }
    // Miejsce w ramce na zmienną.
    pub fn place(&mut self, size: u32) -> Mem {
        let size = size.next_multiple_of(16);
        let k = match self.free.iter().position(|s| self.f.slots[*s as usize] == size) {
            Some(i) => self.free.swap_remove(i),
            None => {
                self.f.slots.push(size);
                self.f.slots.len() as u32 - 1
            }
        };
        Mem { base: Base::Slot(k), off: 0 }
    }
    // Miejsce na wartość tymczasową: wolne znowu po końcu instrukcji.
    pub fn temp(&mut self, size: u32) -> Mem {
        let m = self.place(size);
        if let Base::Slot(k) = m.base {
            self.temps.push(k);
        }
        m
    }
    pub fn give(&mut self, m: Mem) {
        if let Base::Slot(k) = m.base {
            self.free.push(k);
        }
    }
    pub fn temps(&self) -> usize {
        self.temps.len()
    }
    pub fn end_temps(&mut self, from: usize) {
        // Miejsce, w którym leży jeszcze żywa wartość, nie jest wolne.
        let live: Vec<u32> = self.kept.iter().filter_map(|k| if let Held::M(Mem { base: Base::Slot(s), .. }) = k.what { Some(s) } else { None }).collect();
        for k in self.temps.split_off(from) {
            if live.contains(&k) { self.temps.push(k) } else { self.free.push(k) }
        }
    }

    pub fn ins(&mut self, i: Ins) {
        if self.open {
            self.f.blocks[self.cur as usize].ins.push(i);
        }
    }
    pub fn label(&mut self) -> Label {
        self.f.blocks.push(Block { ins: vec![], depth: self.depth });
        self.used.push(false);
        self.f.blocks.len() as Label - 1
    }
    pub fn start(&mut self, l: Label) {
        debug_assert!(!self.open || self.f.order.is_empty());
        self.open = self.used[l as usize];
        if self.open {
            self.f.blocks[l as usize].depth = self.depth;
            self.f.order.push(l);
            self.cur = l;
        }
    }
    fn close(&mut self, i: Ins, to: &[Label]) {
        if self.open {
            for l in to {
                self.used[*l as usize] = true;
            }
            self.ins(i);
            self.open = false;
        }
    }
    pub fn jmp(&mut self, l: Label) {
        self.close(Ins::Jmp(l), &[l]);
    }
    pub fn br(&mut self, c: Cc, a: Reg, b: Opnd, yes: Label, no: Label) {
        self.close(Ins::Br(c, a, b, yes, no), &[yes, no]);
    }
    pub fn fbr(&mut self, c: Cc, a: Reg, b: Reg, yes: Label, no: Label) {
        self.close(Ins::FBr(c, a, b, yes, no), &[yes, no]);
    }
    pub fn ret(&mut self, r: Option<Reg>) {
        self.close(Ins::Ret(r), &[]);
    }
    pub fn fail(&mut self, e: Reg) {
        let c = self.clean();
        self.close(Ins::Fail(e, c), &[]);
    }
    pub fn deeper(&mut self, by: i32) {
        self.depth = (self.depth as i32 + by) as u32;
    }

    // ---------- wartości do zwolnienia ----------

    fn id(&mut self, c: Clean) -> CleanId {
        if let Some(i) = self.ids.get(&c) {
            return *i;
        }
        let i = self.f.cleans.len() as CleanId;
        self.f.cleans.push(c);
        self.ids.insert(c, i);
        i
    }
    // Co zwolnić, gdy w tym miejscu wystąpi błąd.
    pub fn clean(&mut self) -> CleanId {
        self.risks += 1;
        self.kept.last().map_or(DONE, |k| k.id)
    }
    pub fn hold(&mut self, what: Held, rep: u32) -> u32 {
        let next = self.kept.last().map_or(DONE, |k| k.id);
        let id = self.id(Clean { rep, what, next });
        self.toks += 1;
        self.kept.push(Kept { tok: self.toks, what, rep, id });
        self.toks
    }
    // Wartość zmienia właściciela: ta funkcja już jej nie zwalnia.
    pub fn let_go(&mut self, tok: u32) -> (Held, u32) {
        let i = self.kept.iter().rposition(|k| k.tok == tok).expect("wartość bez właściciela");
        let k = self.kept.remove(i);
        for j in i..self.kept.len() {
            let next = if j == 0 { DONE } else { self.kept[j - 1].id };
            let Kept { rep, what, .. } = self.kept[j];
            self.kept[j].id = self.id(Clean { rep, what, next });
        }
        (k.what, k.rep)
    }
    // Wartość na spód listy: `return` jej nie zwalnia.
    pub fn to_bottom(&mut self, tok: u32) {
        let (what, rep) = self.let_go(tok);
        self.kept.insert(0, Kept { tok, what, rep, id: DONE });
        for j in 0..self.kept.len() {
            let next = if j == 0 { DONE } else { self.kept[j - 1].id };
            let Kept { rep, what, .. } = self.kept[j];
            self.kept[j].id = self.id(Clean { rep, what, next });
        }
    }
    // Lista na czas drogi, która kończy się wyjściem.
    pub fn save(&self) -> Saved {
        Saved(self.kept.clone())
    }
    pub fn restore(&mut self, s: Saved) {
        self.kept = s.0;
    }
    pub fn held(&self) -> usize {
        self.kept.len()
    }
    pub fn drop_what(&mut self, what: Held, rep: u32) {
        self.ins(match what {
            Held::R(r) => Ins::Drop(r, rep),
            Held::M(m) => Ins::DropM(m, rep),
        });
    }
    // Zwalnia wartość i o niej zapomina.
    pub fn drop_tok(&mut self, tok: u32) {
        let (w, r) = self.let_go(tok);
        self.drop_what(w, r);
    }
    // Zwalnia wszystko powyżej `n`, ale lista się nie zmienia: kod za tym miejscem to inna droga.
    pub fn drop_down_to(&mut self, n: usize, skip: &dyn Fn(u32) -> bool) {
        for k in self.kept[n..].to_vec().into_iter().rev() {
            if !skip(k.tok) {
                self.drop_what(k.what, k.rep);
            }
        }
    }
    pub fn forget_to(&mut self, n: usize) {
        self.kept.truncate(n);
    }

    // ---------- próba ----------

    // Kod napisany od znacznika można wycofać.
    // Int poza zakresem to błąd. Które końce trzeba sprawdzić, mówią low i high.
    pub fn in_range(&mut self, r: Reg, low: bool, high: bool) {
        let Some((no, _)) = self.soft.filter(|s| s.1 == self.held()) else {
            let c = self.clean();
            return self.ins(Ins::Chk(r, low, high, c));
        };
        let max = crate::runtime::MAX_SAFE;
        for (on, cc, x) in [(low, Cc::Lt, -max), (high, Cc::Gt, max)] {
            if on {
                let ok = self.label();
                self.br(cc, r, Opnd::I(x), no, ok);
                self.start(ok);
            }
        }
    }
    pub fn mark(&self) -> Mark {
        let ins = if self.open { self.f.blocks[self.cur as usize].ins.len() } else { 0 };
        Mark { blocks: self.f.blocks.len(), order: self.f.order.len(), cur: self.cur, ins, risks: self.risks, depth: self.depth }
    }
    pub fn risky(&self, m: &Mark) -> bool {
        self.risks != m.risks
    }
    pub fn undo(&mut self, m: Mark) {
        self.f.blocks.truncate(m.blocks);
        self.used.truncate(m.blocks);
        self.f.order.truncate(m.order);
        self.cur = m.cur;
        self.f.blocks[m.cur as usize].ins.truncate(m.ins);
        self.open = true;
        self.depth = m.depth;
        self.risks = m.risks;
        // Listy zwalniania mogły wspominać wycofane rejestry; nikt już ich nie używa.
    }
}
