// Dane programu: opis typów, stałe i teksty. Czyta je `Rd` w help.rs.

use std::collections::HashMap;

#[derive(Default)]
pub struct Data {
    pub b: Vec<u8>,
    texts: HashMap<Vec<u8>, u32>,
    descs: HashMap<Vec<u32>, u32>,
    // Miejsca, w które po złożeniu kodu trzeba wpisać położenie funkcji: (miejsce, numer funkcji).
    pub fns: Vec<(u32, u32)>,
}

// Opis w trakcie pisania. Trafia do danych w całości, bo teksty wchodzą do danych osobno.
#[derive(Default, Clone)]
pub struct Desc {
    pub w: Vec<u32>,
    pub fns: Vec<(u32, u32)>,
}
impl Desc {
    pub fn n(&mut self, x: u32) -> &mut Desc {
        self.w.push(x);
        self
    }
    pub fn long(&mut self, x: u64) -> &mut Desc {
        self.n(x as u32).n((x >> 32) as u32)
    }
    pub fn f(&mut self, id: u32) -> &mut Desc {
        self.fns.push((self.w.len() as u32, id));
        self.n(0)
    }
    pub fn s(&mut self, d: &mut Data, t: &str) -> &mut Desc {
        self.bytes(d, t.as_bytes())
    }
    pub fn bytes(&mut self, d: &mut Data, t: &[u8]) -> &mut Desc {
        let off = d.text(t);
        self.n(off).n(t.len() as u32)
    }
    pub fn opt(&mut self, d: &mut Data, t: Option<&str>) -> &mut Desc {
        match t {
            None => self.n(0),
            Some(t) => self.n(1).s(d, t),
        }
    }
    pub fn add(&mut self, o: &Desc) -> &mut Desc {
        let at = self.w.len() as u32;
        self.fns.extend(o.fns.iter().map(|(p, id)| (p + at, *id)));
        self.w.extend(&o.w);
        self
    }
}

impl Data {
    pub fn text(&mut self, t: &[u8]) -> u32 {
        if let Some(o) = self.texts.get(t) {
            return *o;
        }
        let o = self.b.len() as u32;
        self.b.extend(t);
        self.texts.insert(t.to_vec(), o);
        o
    }
    pub fn put(&mut self, d: &Desc) -> u32 {
        if let (true, Some(o)) = (d.fns.is_empty(), self.descs.get(&d.w)) {
            return *o;
        }
        while self.b.len() % 4 != 0 {
            self.b.push(0);
        }
        let o = self.b.len() as u32;
        self.b.extend(d.w.iter().flat_map(|x| x.to_le_bytes()));
        self.fns.extend(d.fns.iter().map(|(p, id)| (o + p * 4, *id)));
        if d.fns.is_empty() {
            self.descs.insert(d.w.clone(), o);
        }
        o
    }
}
