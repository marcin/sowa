// `sowa run`: kod maszynowy trafia prosto do pamięci i od razu działa.

use crate::runtime::tr;
use super::arm::Sym;
use super::program::compile;
use crate::env::Env;
use crate::project::Project;
use crate::runtime::{help, main_thread};

unsafe extern "C" {
    fn mmap(a: *mut u8, n: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8;
    fn mprotect(a: *mut u8, n: usize, prot: i32) -> i32;
    fn sys_icache_invalidate(a: *mut u8, n: usize);
}
const PAGE: usize = 1 << 14;
const STACK: usize = 512 << 20;

// Err: program używa czegoś, czego ten kompilator jeszcze nie umie. Nic się wtedy nie uruchomiło.
pub fn run(project: &Project, env: &Env, res: &[String], fakes: &[String]) -> Result<i32, String> {
    let r = std::thread::scope(|s| {
        let work = main_thread::work();
        let serves = work.is_some();
        let program = std::thread::Builder::new().stack_size(STACK).spawn_scoped(s, move || {
            let _work = work;
            let (data, code, ones) = load(project, env, res, fakes)?;
            // SAFETY: pamięć zostaje do końca procesu, a dane i kod opisują ten sam program.
            unsafe {
                help::overflow::catch();
                help::start(data, code, ones, false);
            }
            Ok(())
        });
        // Okno działa tylko w głównym wątku (main_thread w runtime.rs).
        if serves {
            main_thread::serve();
        }
        program.map(|t| t.join())
    });
    match r {
        Ok(Ok(Ok(()))) => Ok(0),
        Ok(Ok(Err(e))) => Err(e),
        _ => Ok(101),
    }
}

// Kod, dane i wspólne bloki wariantów w pamięci; kod można potem tylko wykonać.
fn load(project: &Project, env: &Env, res: &[String], fakes: &[String]) -> Result<(*const u8, usize, usize), String> {
    let mut p = compile(project, env, res, fakes, false)?;
    // Runtime może leżeć dalej, niż sięga zwykłe wywołanie, więc prowadzi do niego skok przez rejestr.
    let mut stubs: Vec<u32> = p.code.uses().filter_map(|s| if let Sym::Help(h) = s { Some(h) } else { None }).collect();
    stubs.sort();
    stubs.dedup();
    let first = p.code.w.len();
    for h in &stubs {
        let at = help::TABLE[*h as usize].1.0 as u64;
        // movz, movk, movk x16; br x16.
        p.code.w.extend([
            0xd280_0010 | (at as u32 & 0xffff) << 5,
            0xf2a0_0010 | ((at >> 16) as u32 & 0xffff) << 5,
            0xf2c0_0010 | ((at >> 32) as u32 & 0xffff) << 5,
            0xd61f_0200,
        ]);
    }
    let code = (p.code.w.len() * 4).next_multiple_of(PAGE);
    let ones = (code + p.data.len()).next_multiple_of(16);
    let size = ones + 16 * p.ones.max(1);
    // SAFETY: nowy obszar o tym rozmiarze; kod i dane mieszczą się w swoich częściach.
    unsafe {
        let m = mmap(std::ptr::null_mut(), size, 3, 0x1002, -1, 0);
        if m as isize == -1 {
            return Err(tr("no memory for the program code", "brak pamięci na kod programu").into());
        }
        let stub = |h: u32| m as u64 + 4 * (first + 4 * stubs.binary_search(&h).unwrap()) as u64;
        p.code.link(m as u64, (m as usize + code) as u64, (m as usize + ones) as u64, &stub)?;
        p.place();
        std::ptr::copy_nonoverlapping(p.code.w.as_ptr() as *const u8, m, p.code.w.len() * 4);
        std::ptr::copy_nonoverlapping(p.data.as_ptr(), m.add(code), p.data.len());
        if mprotect(m, code, 5) != 0 {
            return Err(tr("the system does not allow running code from memory", "system nie pozwala uruchomić kodu z pamięci").into());
        }
        sys_icache_invalidate(m, code);
        Ok((m.add(code), m as usize, m as usize + ones))
    }
}
