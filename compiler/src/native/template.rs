// Szablon programu z `sowa build`: build.rs dokleja ten moduł do runtime.rs i kompiluje dwa gotowe programy
// (mini i full). `image::link` wpisuje w segment __SOWA kod i dane programu.
//
// Segment zaczyna się nagłówkiem 16 B: u64 z przesunięciem danych względem początku kodu i u64 zero. Za nim
// jest kod, a za kodem dane. W samym szablonie zamiast przesunięcia są same jedynki: taki plik wypisuje
// adresy kodu i pomocników, które build.rs wbudowuje w `sowa`.
use super::help;

#[used]
#[unsafe(link_section = "__SOWA,__code")]
static SLOT: [u64; 2048] = [u64::MAX; 2048];

// Wspólne bloki wariantów bez pól (Ins::One), po 16 bajtów.
pub const ONES: usize = 4096;
static mut SHARED: [u128; ONES] = [0; ONES];

pub fn run() {
    // SAFETY: segment ma co najmniej nagłówek; black_box, bo jego zawartość zmienia się po kompilacji.
    unsafe {
        let slot = std::hint::black_box(SLOT.as_ptr());
        let data = std::ptr::read_volatile(slot);
        if data == u64::MAX {
            return addresses(slot as usize);
        }
        // W mini obsługę przepełnienia stosu ustawia ministd.rs.
        #[cfg(not(sowa_mini))]
        help::overflow::catch();
        let code = slot.add(2) as *const u8;
        help::start(code.add(data as usize), code as usize, &raw mut SHARED as usize);
    }
}

// Kod programu czyta listę wprost z pamięci (CAP, PTR, LEN w expr.rs), a układ Rc i Vec to sprawa biblioteki
// Rusta. Gdy nowa wersja go zmieni, ma się nie udać budowa kompilatora, a nie działanie programów.
fn layout() {
    use std::prelude::v1::*;
    let mut xs: Vec<u64> = Vec::with_capacity(5);
    xs.extend([7, 8, 9]);
    let p = xs.as_ptr() as usize;
    let l = std::rc::Rc::new(xs);
    // SAFETY: blok Rc<Vec<_>> ma dwa liczniki i trzy słowa wektora.
    let w = unsafe { *((std::rc::Rc::as_ptr(&l) as *const u8).sub(16) as *const [usize; 5]) };
    assert!(w == [1, 1, 5, p, 3], "Rc<Vec> ma inny układ niż w native/expr.rs");
}

// Adres początku kodu, adresy pomocników i wspólnych bloków bez przesunięcia ASLR, po jednym w wierszu.
fn addresses(slot: usize) {
    layout();
    unsafe extern "C" {
        fn _dyld_get_image_vmaddr_slide(i: u32) -> isize;
    }
    // SAFETY: obraz 0 to ten program.
    let slide = unsafe { _dyld_get_image_vmaddr_slide(0) } as usize;
    println!("{}", slot + 16 - slide);
    for (_, f) in &help::TABLE {
        println!("{}", f.0 as usize - slide);
    }
    println!("{}", &raw const SHARED as usize - slide);
}
