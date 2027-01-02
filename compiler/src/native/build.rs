// `sowa build`: program jako plik wykonywalny, bez rustc i bez linkera.

use crate::runtime::tr;
use super::image::{self, Kind};
use super::program::{Program, compile};
use crate::env::Env;
use crate::project::Project;
use crate::toml::Value;
use std::path::Path;

fn uses(project: &Project, ty: &str) -> bool {
    let entries = project.toml.get("resources").into_iter().flatten();
    entries.filter_map(|e| e.value.get("type")).any(|t| matches!(t, Value::Str(s) if s == ty))
}

pub fn kind(project: &Project) -> Kind {
    // Pełny szablon ma `std` z wątkami i siecią; reszcie programów wystarcza mały.
    if ["Server", "Files", "ExecutableFiles", "Tcp"].iter().any(|t| uses(project, t)) { Kind::Full } else { Kind::Mini }
}

// Wpisuje w kod adresy, pod którymi będzie leżał w pliku.
pub fn link(kind: Kind, p: &mut Program) -> Result<(), String> {
    if p.ones > image::ONES {
        return Err(tr("too many variants without fields", "za dużo wariantów bez pól").into());
    }
    let base = image::code_base(kind);
    let data = base + (p.code.w.len() as u64 * 4).next_multiple_of(16);
    p.code.link(base, data, image::ones(kind), &|h| image::helper(kind, h))
}

// Biblioteka z programem dla aplikacji na Androida.
pub fn android(project: &Project, env: &Env, res: &[String], fakes: &[String]) -> Result<Vec<u8>, String> {
    let mut p = compile(project, env, res, fakes, true)?;
    link(Kind::Android, &mut p)?;
    p.place();
    image::link_android(&p.bytes(), &p.data)
}

// Err: program używa czegoś, czego ten kompilator jeszcze nie umie, albo pliku nie da się zapisać.
pub fn build(project: &Project, env: &Env, res: &[String], fakes: &[String], exe: &Path) -> Result<(), String> {
    let mut p = compile(project, env, res, fakes, true)?;
    let kind = kind(project);
    link(kind, &mut p)?;
    p.place();
    let ident = exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    image::write(exe, &image::link(kind, &p.bytes(), &p.data, &ident)?)
}
