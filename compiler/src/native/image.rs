// Plik wykonywalny bez linkera (macOS, arm64). `sowa` ma w sobie dwa szablony (template.rs, build.rs):
// zlinkowany runtime z pustym segmentem __SOWA tuż przed __LINKEDIT. Program to kopia szablonu, w której ten
// segment dostaje kod maszynowy i dane, __LINKEDIT przesuwa się za niego, a całość dostaje podpis ad hoc:
// bez podpisu system nie uruchomi programu na arm64. Skróty niezmienionych stron bierze z podpisu szablonu.

use crate::runtime::tr;
use super::sha::sha256;
use std::path::Path;

// Mini: bez `std`, dla programów bez zasobów Server, Files i ExecutableFiles. Full: reszta.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Mini,
    Full,
    // Aplikacja na Androida: biblioteka ELF.
    Android,
}
// Szablon i jego tablica adresów: początek kodu, potem pomocnicy.
fn template(kind: Kind) -> (&'static [u8], &'static [u8]) {
    match kind {
        Kind::Mini => (include_bytes!(concat!(env!("OUT_DIR"), "/mini.bin")), include_bytes!(concat!(env!("OUT_DIR"), "/mini.tab"))),
        Kind::Full => (include_bytes!(concat!(env!("OUT_DIR"), "/full.bin")), include_bytes!(concat!(env!("OUT_DIR"), "/full.tab"))),
        Kind::Android => (include_bytes!(concat!(env!("OUT_DIR"), "/android.bin")), include_bytes!(concat!(env!("OUT_DIR"), "/android.tab"))),
    }
}
// Szablony dla kompilatora w Sowie, który czyta je z plików.
pub fn export(dir: &Path) -> Result<(), String> {
    for (kind, name) in [(Kind::Mini, "mini"), (Kind::Full, "full")] {
        let (bin, tab) = template(kind);
        for (ext, b) in [("bin", bin), ("tab", tab)] {
            let at = dir.join(format!("{name}.{ext}"));
            std::fs::write(&at, b).map_err(|e| format!("{}: {}", at.display(), e))?;
        }
    }
    Ok(())
}
// Nagłówek segmentu __SOWA przed kodem (patrz template.rs).
const HEAD: usize = 16;

const LC_SYMTAB: u32 = 2;
const LC_DYSYMTAB: u32 = 0xb;
const LC_SEGMENT_64: u32 = 0x19;
const LC_DYLD_INFO: u32 = 0x22;
const LC_DYLD_INFO_ONLY: u32 = 0x8000_0022;
const LC_CODE_SIGNATURE: u32 = 0x1d;
const VM_PAGE: usize = 16 << 10;
const HASH_PAGE: usize = 4 << 10;

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}
fn u64_at(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}
fn put32(b: &mut [u8], at: usize, x: u32) {
    b[at..at + 4].copy_from_slice(&x.to_le_bytes());
}
fn put64(b: &mut [u8], at: usize, x: u64) {
    b[at..at + 8].copy_from_slice(&x.to_le_bytes());
}
fn up(x: usize, to: usize) -> usize {
    x.next_multiple_of(to)
}

// Polecenia ładowania: rodzaj i miejsce w pliku.
fn commands(b: &[u8]) -> impl Iterator<Item = (u32, usize)> + '_ {
    let mut at = 32;
    (0..u32_at(b, 16)).map(move |_| {
        let c = (u32_at(b, at), at);
        at += u32_at(b, at + 4) as usize;
        c
    })
}
fn segment(b: &[u8], name: &str) -> Option<usize> {
    commands(b).find(|&(c, at)| c == LC_SEGMENT_64 && b[at + 8..at + 24].split(|x| *x == 0).next() == Some(name.as_bytes())).map(|c| c.1)
}

// Adres (bez przesunięcia ASLR), pod którym będzie pierwszy bajt kodu.
pub fn code_base(kind: Kind) -> u64 {
    u64_at(template(kind).1, 0)
}

// Ile wspólnych bloków wariantów bez pól mieści szablon (template.rs) i gdzie leżą: za pomocnikami.
pub const ONES: usize = 4096;
pub fn ones(kind: Kind) -> u64 {
    helper(kind, crate::runtime::help::TABLE.len() as u32)
}

// Adres pomocnika o numerze i z help::TABLE.
pub fn helper(kind: Kind, i: u32) -> u64 {
    u64_at(template(kind).1, 8 + 8 * i as usize)
}

// Czego zabrakło przy budowaniu `sowa`, żeby umiała robić aplikacje na Androida.
pub fn no_android() -> Option<&'static str> {
    template(Kind::Android).0.is_empty().then_some(include_str!(concat!(env!("OUT_DIR"), "/android.txt")))
}
// Biblioteka z kodem i danymi programu w nowym segmencie na końcu. Układ jest taki jak w __SOWA.
pub fn link_android(code: &[u8], data: &[u8]) -> Result<Vec<u8>, String> {
    let (template, tab) = template(Kind::Android);
    let at = tab.len() - 16;
    let (table, table_address) = (u64_at(tab, at) as usize, u64_at(tab, at + 8));
    let address = code_base(Kind::Android) - HEAD as u64;
    let data_at = up(code.len(), 16);
    let start = up(template.len(), VM_PAGE);
    let len = HEAD + data_at + data.len();
    let mut b = template.to_vec();
    b.resize(start, 0);
    b.extend_from_slice(&(data_at as u64).to_le_bytes());
    b.extend_from_slice(&[0; 8]);
    b.extend_from_slice(code);
    b.resize(start + HEAD + data_at, 0);
    b.extend_from_slice(data);
    put64(&mut b, table, address - table_address);
    // Opis segmentu zajmuje miejsce PT_GNU_STACK, którego w bibliotece nikt nie czyta.
    const PT_LOAD: u32 = 1;
    const PT_GNU_STACK: u32 = 0x6474_e551;
    let (first, count) = (u64_at(template, 32) as usize, u16::from_le_bytes([template[56], template[57]]) as usize);
    let free = (0..count).map(|i| first + 56 * i).find(|at| u32_at(template, *at) == PT_GNU_STACK);
    let free = free.ok_or(tr("the template has no PT_GNU_STACK segment", "szablon bez segmentu PT_GNU_STACK"))?;
    put32(&mut b, free, PT_LOAD);
    // Czytanie i wykonywanie.
    put32(&mut b, free + 4, 5);
    for (i, x) in [start as u64, address, address, len as u64, len as u64, VM_PAGE as u64].into_iter().enumerate() {
        put64(&mut b, free + 8 + 8 * i, x);
    }
    Ok(b)
}

// Skróty stron z podpisu szablonu, jeśli linker liczył je tak samo: SHA-256, strony 4 KiB.
fn old_hashes(t: &[u8], sign_at: usize) -> Option<&[u8]> {
    let be = |at: usize| u32::from_be_bytes(t[at..at + 4].try_into().unwrap()) as usize;
    let dir = (0..be(sign_at + 8)).map(|i| sign_at + 12 + 8 * i).find(|&at| be(at) == 0).map(|at| sign_at + be(at + 4))?;
    // hashSize, hashType, platform, pageSize.
    if t[dir + 36] != 32 || t[dir + 37] != 2 || t[dir + 39] != 12 || be(dir + 32) != sign_at {
        return None;
    }
    let at = dir + be(dir + 16);
    Some(&t[at..at + 32 * be(dir + 28)])
}

// Szablon z kodem i danymi programu w __SOWA, podpisany. Dane leżą za kodem, od code.len() zaokrąglonego
// w górę do 16.
pub fn link(kind: Kind, code: &[u8], data: &[u8], ident: &str) -> Result<Vec<u8>, String> {
    let template = template(kind).0;
    let sowa = segment(template, "__SOWA").ok_or(tr("the template has no __SOWA segment", "szablon bez segmentu __SOWA"))?;
    let edit = segment(template, "__LINKEDIT").ok_or(tr("the template has no __LINKEDIT segment", "szablon bez segmentu __LINKEDIT"))?;
    let start = u64_at(template, sowa + 40) as usize;
    let old_edit = u64_at(template, edit + 40) as usize;
    let sign = commands(template).find(|c| c.0 == LC_CODE_SIGNATURE).ok_or(tr("the template has no signature", "szablon bez podpisu"))?.1;
    let edit_end = u32_at(template, sign + 8) as usize;
    let data_at = up(code.len(), 16);
    let len = HEAD + data_at + data.len();
    let size = up(len, VM_PAGE);
    let new_edit = start + size;
    // Podpis: nagłówki, nazwa i skrót każdej strony przed nim.
    let sign_at = up(new_edit + edit_end - old_edit, 16);
    // Pola w pliku i w podpisie mają 32 bity.
    if sign_at > i32::MAX as usize {
        return Err(tr("the program is too big", "program jest za duży").into());
    }
    let pages = sign_at.div_ceil(HASH_PAGE);
    let hashes = 88 + ident.len() + 1;
    let dir_len = hashes + 32 * pages;
    let sign_len = up(20 + dir_len, 16);

    let mut b = Vec::with_capacity(sign_at + sign_len);
    b.extend_from_slice(&template[..start]);
    b.extend_from_slice(&(data_at as u64).to_le_bytes());
    b.extend_from_slice(&[0; 8]);
    b.extend_from_slice(code);
    b.resize(start + HEAD + data_at, 0);
    b.extend_from_slice(data);
    b.resize(new_edit, 0);
    b.extend_from_slice(&template[old_edit..edit_end]);
    b.resize(sign_at, 0);

    put64(&mut b, sowa + 32, size as u64);
    put64(&mut b, sowa + 48, size as u64);
    put32(&mut b, sowa + 56, 5);
    put32(&mut b, sowa + 60, 5);
    // Jedyna sekcja segmentu: rozmiar i cecha „same instrukcje”.
    put64(&mut b, sowa + 72 + 40, len as u64);
    put32(&mut b, sowa + 72 + 64, 0x8000_0400);
    let addr = u64_at(&b, sowa + 24) + size as u64;
    let edit_len = sign_at + sign_len - new_edit;
    put64(&mut b, edit + 24, addr);
    put64(&mut b, edit + 32, up(edit_len, VM_PAGE) as u64);
    put64(&mut b, edit + 40, new_edit as u64);
    put64(&mut b, edit + 48, edit_len as u64);
    for (c, at) in commands(template) {
        // Pola z miejscem w pliku; leżą w __LINKEDIT, więc przesuwają się razem z nim.
        let fields: &[usize] = match c {
            LC_SYMTAB => &[8, 16],
            LC_DYSYMTAB => &[32, 40, 48, 56, 64, 72],
            LC_DYLD_INFO | LC_DYLD_INFO_ONLY => &[8, 16, 24, 32, 40],
            // FUNCTION_STARTS, DATA_IN_CODE, EXPORTS_TRIE, CHAINED_FIXUPS i podobne.
            0x1e | 0x26 | 0x29 | 0x2b | 0x2e | 0x8000_0033 | 0x8000_0034 => &[8],
            _ => &[],
        };
        for f in fields {
            let x = u32_at(&b, at + f) as usize;
            if x >= old_edit {
                put32(&mut b, at + f, (x - old_edit + new_edit) as u32);
            }
        }
    }
    put32(&mut b, sign + 8, sign_at as u32);
    put32(&mut b, sign + 12, sign_len as u32);

    // SuperBlob z jednym CodeDirectory; liczby w podpisie są big-endian.
    let text = segment(template, "__TEXT").ok_or(tr("the template has no __TEXT segment", "szablon bez segmentu __TEXT"))?;
    let limit = u64_at(template, text + 48);
    let mut sig: Vec<u8> = Vec::with_capacity(sign_len);
    let mut w = |x: u32| sig.extend_from_slice(&x.to_be_bytes());
    for x in [0xfade_0cc0, 20 + dir_len as u32, 1, 0, 20] {
        w(x);
    }
    // Wersja 2.4 z zakresem segmentu __TEXT, flagi: ad hoc i podpisany przez linker.
    for x in [0xfade_0c02, dir_len as u32, 0x20400, 0x20002, hashes as u32, 88, 0, pages as u32, sign_at as u32] {
        w(x);
    }
    // Rozmiar i rodzaj skrótu (SHA-256), log2 strony.
    w(0x2002_000c);
    for x in [0, 0, 0, 0, 0, 0, 0, 0, 0, limit as u32, 0, 1] {
        w(x);
    }
    sig.extend_from_slice(ident.as_bytes());
    sig.push(0);
    // Strony przed __SOWA i od __LINKEDIT są jak w szablonie (przesunięcie to wielokrotność strony), poza
    // pierwszymi, w których są zmienione nagłówki.
    let old = old_hashes(template, edit_end);
    let changed = 32 + u32_at(template, 20) as usize;
    for (i, p) in b.chunks(HASH_PAGE).enumerate() {
        let at = i * HASH_PAGE;
        let from = if at >= new_edit {
            Some((at - new_edit + old_edit) / HASH_PAGE)
        } else if at >= changed && at + HASH_PAGE <= start {
            Some(i)
        } else {
            None
        };
        match from.zip(old).and_then(|(j, old)| old.get(32 * j..32 * j + 32)) {
            Some(h) => sig.extend_from_slice(h),
            None => sig.extend_from_slice(&sha256(p)),
        }
    }
    sig.resize(sign_len, 0);
    b.extend_from_slice(&sig);
    Ok(b)
}

// Platforma w LC_BUILD_VERSION. Podpis trzeba potem zrobić od nowa.
pub fn for_phone(b: &mut [u8], simulator: bool) -> Result<(), String> {
    const LC_BUILD_VERSION: u32 = 0x32;
    let at = commands(b).find(|c| c.0 == LC_BUILD_VERSION).ok_or(tr("the template has no platform", "szablon bez platformy"))?.1;
    // Platforma (2 to iOS, 7 to symulator), najstarszy iOS 17.0 i SDK 26.2.
    for (i, x) in [if simulator { 7 } else { 2 }, 17 << 16, 26 << 16 | 2 << 8].into_iter().enumerate() {
        put32(b, at + 8 + 4 * i, x);
    }
    Ok(())
}

pub fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    crate::runtime::write_executable(path, bytes).map_err(|e| format!("{}: {}", path.display(), e))
}

// Programy z ręcznie wpisanych instrukcji: sprawdzają szablony, składanie, podpis i start.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::help::TABLE;
    use std::process::{Command, Output};

    const SP: u32 = 31;
    const RET: u32 = 0xd65f03c0;
    const NOP: u32 = 0xd503201f;

    fn push(n: u32) -> u32 {
        0xa9800000 | ((0x80 - n / 8) & 0x7f) << 15 | 30 << 10 | SP << 5 | 29
    }
    fn pop(n: u32) -> u32 {
        0xa8c00000 | (n / 8) << 15 | 30 << 10 | SP << 5 | 29
    }
    fn movz(d: u32, x: u32, shift: u32) -> u32 {
        0xd2800000 | (shift / 16) << 21 | x << 5 | d
    }
    fn add_sp(d: u32, x: u32) -> u32 {
        0x91000000 | x << 10 | SP << 5 | d
    }
    fn ldr_sp(t: u32, at: u32) -> u32 {
        0xf9400000 | (at / 8) << 10 | SP << 5 | t
    }
    fn str_sp(t: u32, at: u32) -> u32 {
        0xf9000000 | (at / 8) << 10 | SP << 5 | t
    }
    // Zapisuje tag V::Unit pod adresem z rejestru n.
    fn unit(n: u32) -> u32 {
        0x3900001f | n << 5
    }

    struct Asm {
        kind: Kind,
        code: Vec<u32>,
    }
    impl Asm {
        fn op(&mut self, ops: &[u32]) {
            self.code.extend_from_slice(ops);
        }
        fn bl_at(&mut self, words: i64) {
            self.op(&[0x9400_0000 | (words as u32 & 0x3ff_ffff)]);
        }
        fn call(&mut self, name: &str) {
            let i = TABLE.iter().position(|f| f.0 == name).unwrap();
            let at = code_base(self.kind) + 4 * self.code.len() as u64;
            self.bl_at((helper(self.kind, i as u32) as i64 - at as i64) / 4);
        }
        fn bytes(&self) -> Vec<u8> {
            self.code.iter().flat_map(|x| x.to_le_bytes()).collect()
        }
        // main, który wypisuje 42 na terminalu: s_int i write_.
        fn print(&mut self) {
            self.op(&[push(96), str_sp(1, 16), str_sp(2, 24), add_sp(0, 32), movz(1, 42, 0)]);
            self.call("s_int");
            self.op(&[add_sp(0, 48), ldr_sp(1, 16), add_sp(2, 32), movz(3, 1, 0)]);
            self.call("write_");
            self.op(&[ldr_sp(2, 24), unit(2), pop(96), RET]);
        }
    }

    // Dane w formacie help::start: bez typów, main na początku kodu, zasoby to terminal albo żadne.
    // Teksty leżą za `gap` bajtami, na samym końcu.
    fn data(terminal: bool, gap: usize) -> Vec<u8> {
        let words = if terminal { 4 + 3 + 1 + 4 + 13 + 3 } else { 6 };
        let text = (words * 4 + gap) as u32;
        let mut w: Vec<u32> = vec![0, 0, 0, 0];
        if terminal {
            // Parametry main, a potem zasoby: nazwa, typ, 13 pustych opcji, bez fake, args i public.
            w.extend([1, text, 8, 1, text, 8, text + 8, 8]);
            w.extend([0; 13 + 3]);
        } else {
            w.extend([0, 0]);
        }
        assert_eq!(w.len(), words);
        let mut d: Vec<u8> = w.iter().flat_map(|x| x.to_le_bytes()).collect();
        d.resize(words * 4 + gap, 0xa5);
        d.extend_from_slice(b"terminalTerminal");
        d
    }

    fn build(a: &Asm, data: &[u8], name: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("sowa-image-{}-{name}-{:?}", std::process::id(), a.kind));
        let out = link(a.kind, &a.bytes(), data, "test").unwrap();
        write(&path, &out).unwrap();
        path
    }
    fn run(kind: Kind, name: &str, data: &[u8], make: impl FnOnce(&mut Asm)) -> Output {
        let mut a = Asm { kind, code: vec![] };
        make(&mut a);
        let path = build(&a, data, name);
        let sign = Command::new("codesign").args(["-v", "-v"]).arg(&path).output().unwrap();
        assert!(sign.status.success(), "{}", String::from_utf8_lossy(&sign.stderr));
        let out = Command::new(&path).output().unwrap();
        std::fs::remove_file(&path).unwrap();
        out
    }
    #[track_caller]
    fn expect(o: Output, code: i32, stdout: &str, stderr: &str) {
        let (out, err) = (String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        assert_eq!((o.status.code(), &*out), (Some(code), stdout), "{:?} {err}", o.status);
        if stderr.is_empty() {
            assert_eq!(err, "");
        } else {
            assert!(err.contains(stderr), "{err}");
        }
    }
    const KINDS: [Kind; 2] = [Kind::Mini, Kind::Full];

    #[test]
    fn unit_and_helpers() {
        for k in KINDS {
            expect(run(k, "unit", &data(false, 0), |a| a.op(&[unit(2), movz(1, 0, 0), RET])), 0, "", "");
            let o = run(k, "div", &data(false, 0), |a| {
                a.op(&[push(16)]);
                a.call("err_div");
                // mov x1, x0
                a.op(&[0xaa0003e1, pop(16), RET]);
            });
            expect(o, 1, "", "błąd programu: dzielenie przez zero");
            expect(run(k, "print", &data(true, 0), Asm::print), 0, "42", "");
        }
    }

    #[test]
    fn deep_recursion() {
        for k in KINDS {
            let o = run(k, "deep", &data(false, 0), |a| {
                a.op(&[push(16)]);
                a.bl_at(-1);
            });
            expect(o, 1, "", "błąd programu: zbyt głęboka rekurencja");
        }
    }

    #[test]
    fn large_code_and_data() {
        for k in KINDS {
            let o = run(k, "large", &data(true, 1 << 20), |a| {
                a.op(&[push(16)]);
                a.bl_at(75_000);
                a.op(&[pop(16), RET]);
                a.code.resize(1 + 75_000, NOP);
                a.print();
            });
            expect(o, 0, "42", "");
        }
    }

    // Panika w pomocniku: w mini kończy program, w full staje się błędem wywołania, a wywołujący działa dalej.
    #[test]
    fn panic_in_helper() {
        let huge = |a: &mut Asm| {
            a.op(&[push(16), movz(0, 0, 0), movz(1, 0x4000, 48)]);
            a.call("l_room");
            a.op(&[movz(1, 0, 0), pop(16), RET]);
        };
        expect(run(Kind::Mini, "panic", &data(false, 0), huge), 101, "", "capacity overflow");
        expect(run(Kind::Full, "panic", &data(false, 0), huge), 1, "", "błąd programu: panika w runtime");
        // main woła domknięcie, które panikuje, wypisuje 42 i oddaje błąd domknięcia.
        let o = run(Kind::Full, "nested", &data(true, 0), |a| {
            a.op(&[push(160), str_sp(1, 16), str_sp(2, 24), add_sp(0, 32), 0, movz(2, 0, 0), movz(3, 0, 0)]);
            let adr = a.code.len() - 3;
            a.call("v_fn");
            a.op(&[add_sp(9, 96), unit(9), add_sp(0, 64), add_sp(1, 32), add_sp(2, 96)]);
            a.call("v_apply");
            a.op(&[str_sp(1, 128), add_sp(0, 136), movz(1, 42, 0)]);
            a.call("s_int");
            a.op(&[add_sp(0, 64), ldr_sp(1, 16), add_sp(2, 136), movz(3, 1, 0)]);
            a.call("write_");
            a.op(&[ldr_sp(1, 128), pop(160), RET]);
            // adr x1, domknięcie
            let off = 4 * (a.code.len() - adr) as u32;
            a.code[adr] = 0x10000000 | (off >> 2) << 5 | 1;
            huge(a);
        });
        expect(o, 1, "42", "błąd programu: panika w runtime");
    }

    // Czasy i rozmiary: cargo test --release --bin sowa image -- --nocapture --ignored
    #[test]
    #[ignore]
    fn measure() {
        use std::time::Instant;
        for kind in KINDS {
            for (words, gap) in [(3, 0), (75_000, 1 << 20)] {
                let mut a = Asm { kind, code: vec![unit(2), movz(1, 0, 0), RET] };
                a.code.resize(words, NOP);
                let (code, data) = (a.bytes(), data(false, gap));
                let path = build(&a, &data, "measure");
                let best = |f: &mut dyn FnMut()| {
                    let mut t: Vec<_> = (0..30).map(|_| { let t = Instant::now(); f(); t.elapsed() }).collect();
                    t.sort();
                    t[t.len() / 2]
                };
                let mut out = vec![];
                let linked = best(&mut || out = link(kind, &code, &data, "test").unwrap());
                let written = best(&mut || write(&path, &out).unwrap());
                let t = Instant::now();
                assert!(Command::new(&path).status().unwrap().success());
                let first = t.elapsed();
                let again = best(&mut || assert!(Command::new(&path).status().unwrap().success()));
                println!("{kind:?} kod {} dane {}: plik {} B, link {linked:?}, write {written:?}, pierwszy start {first:?}, start {again:?}", code.len(), data.len(), out.len());
                std::fs::remove_file(&path).unwrap();
            }
        }
    }
}
