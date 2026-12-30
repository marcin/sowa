// Kod pośredni: bloki instrukcji na wirtualnych rejestrach. Buduje go lower.rs, a na kod maszynowy
// zamienia arm.rs. Rejestr może dostać wartość wiele razy, tak jak zmienna w Sowie.
//
// Wartości szerokie (String to 16 bajtów, wartość dynamiczna to 32) leżą w ramce funkcji, a instrukcje
// dostają ich adresy.

pub type Reg = u32;
pub type Label = u32;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Class {
    Int,
    Float,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Opnd {
    R(Reg),
    I(i64),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Base {
    Slot(u32),
    Reg(Reg),
}
// Miejsce w pamięci.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Mem {
    pub base: Base,
    pub off: i32,
}
impl Mem {
    pub fn at(self, off: i32) -> Mem {
        Mem { off: self.off + off, ..self }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Alu {
    Add,
    Sub,
    Mul,
    And,
    Or,
    Xor,
    Shl,
    Shr,
    Div,
    Rem,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fop {
    Add,
    Sub,
    Mul,
    Div,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fun {
    Sqrt,
    Abs,
}

// Numery warunków jak w ARM64.
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Cc {
    Eq = 0,
    Ne = 1,
    // Bez znaku.
    Hs = 2,
    Lo = 3,
    Mi = 4,
    Pl = 5,
    Hi = 8,
    Ls = 9,
    Ge = 10,
    Lt = 11,
    Gt = 12,
    Le = 13,
}
impl Cc {
    pub fn not(self) -> Cc {
        use Cc::*;
        match self {
            Eq => Ne,
            Ne => Eq,
            Hs => Lo,
            Lo => Hs,
            Mi => Pl,
            Pl => Mi,
            Hi => Ls,
            Ls => Hi,
            Ge => Lt,
            Lt => Ge,
            Gt => Le,
            Le => Gt,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Size {
    B,
    W,
    X,
    D,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Target {
    // Funkcja programu.
    Fn(u32),
    // Funkcja runtime (numer z help.rs).
    Help(u32),
}

// Skąd wziął się błąd. Każdy prowadzi do sprzątania (Clean), a potem do wyjścia z funkcji z błędem.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Why {
    // Liczba spoza zakresu Int.
    Int(Reg),
    // Mnożenie, które nie mieści się nawet w 64 bitach.
    Mul,
    Fin,
    Div,
    // Reszta z dzielenia tej liczby przez zero.
    Rem(Reg),
    // Indeks i długość listy.
    At(Reg, Reg),
}

// Wartości do zwolnienia, gdy błąd przerywa funkcję: lista od ostatnio utworzonej.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Clean {
    pub rep: u32,
    // Wartość w rejestrze (wskaźnik) albo w pamięci.
    pub what: Held,
    pub next: CleanId,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Held {
    R(Reg),
    M(Mem),
}
pub type CleanId = u32;
// Koniec listy: samo wyjście z funkcji.
pub const DONE: CleanId = u32::MAX;

#[derive(Clone, Debug)]
pub enum Ins {
    Int(Reg, i64),
    Flt(Reg, f64),
    Mov(Reg, Reg),
    Bin(Alu, Reg, Reg, Opnd),
    FBin(Fop, Reg, Reg, Reg),
    FUn(Fun, Reg, Reg),
    ToFloat(Reg, Reg),
    // Podłoga; wynik poza zakresem Int wykrywa Chk.
    Floor(Reg, Reg),
    Load(Size, Reg, Mem),
    Store(Size, Opnd, Mem),
    // Element tablicy: adres początku, indeks.
    LoadX(Size, Reg, Reg, Reg),
    Addr(Reg, Mem),
    // Adres bajtu danych programu.
    Data(Reg, u32),
    // Adres funkcji programu.
    Code(Reg, u32),
    // Adres wspólnego bloku wariantu bez pól.
    One(Reg, u32),
    Copy(Mem, Mem, u32),
    Set(Cc, Reg, Reg, Opnd),
    FSet(Cc, Reg, Reg, Reg),
    // Gdy warunek jest spełniony, pierwszy rejestr, inaczej drugi (None to zero).
    Sel(Cc, Reg, Reg, Opnd, Reg, Option<Reg>),
    Call { f: Target, args: Vec<Opnd>, ret: Option<Reg>, err: Option<CleanId> },
    // Wynik poza zakresem Int: (sprawdź dół, sprawdź górę).
    Chk(Reg, bool, bool, CleanId),
    MulChk(Reg, Reg, Opnd, CleanId),
    FChk(Reg, CleanId),
    // Skok do błędu, gdy warunek jest spełniony.
    Trap(Cc, Reg, Opnd, Why, CleanId),
    // Licznik referencji pod adresem: +1; przy 0 (pusta wartość) nic.
    Inc(Reg),
    // Zwolnienie wartości pod wskaźnikiem; 0 to pusta wartość.
    Drop(Reg, u32),
    // Zwolnienie wartości w pamięci (rodzaj z tablicy reps).
    DropM(Mem, u32),
    Jmp(Label),
    Br(Cc, Reg, Opnd, Label, Label),
    FBr(Cc, Reg, Reg, Label, Label),
    Ret(Option<Reg>),
    // Wyjście z błędem z rejestru, po sprzątaniu.
    Fail(Reg, CleanId),
}

#[derive(Clone)]
pub struct Block {
    pub ins: Vec<Ins>,
    pub depth: u32,
}

pub struct Func {
    pub name: String,
    pub params: Vec<Reg>,
    pub regs: Vec<Class>,
    // Rozmiary miejsc w ramce, w bajtach (wielokrotność 16).
    pub slots: Vec<u32>,
    pub blocks: Vec<Block>,
    // Kolejność bloków w kodzie.
    pub order: Vec<Label>,
    pub cleans: Vec<Clean>,
    // Wyjścia sprawdzane przed założeniem ramki: gdy (parametr, warunek, z czym) się zgadza, wynikiem jest
    // ostatnia wartość. Rejestry to tylko parametry.
    pub early: Vec<(Cc, Reg, Opnd, Opnd)>,
}

impl Func {
    // Do szukania błędów w kompilatorze (SOWA_IR=1).
    pub fn show(&self, id: usize) -> String {
        let regs: String = self.regs.iter().map(|c| if *c == Class::Int { 'i' } else { 'f' }).collect();
        let mut s = format!("fn {} {} {:?} miejsca {:?} bloki {} rejestry {}\n", id, self.name, self.params, self.slots, self.blocks.len(), regs);
        for (cc, r, a, b) in &self.early {
            s.push_str(&format!("  wcześnie {:?} {} {:?} {:?}\n", cc, r, a, b));
        }
        for l in &self.order {
            s.push_str(&format!("{}: {}\n", l, self.blocks[*l as usize].depth));
            for i in &self.blocks[*l as usize].ins {
                s.push_str(&format!("    {:?}\n", i));
            }
        }
        for (i, c) in self.cleans.iter().enumerate() {
            s.push_str(&format!("  sprzątanie {}: {:?}\n", i, c));
        }
        s
    }
}
