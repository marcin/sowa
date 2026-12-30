// `sowa build`: program jako plik wykonywalny, bez rustc i bez linkera.

use super::image::{self, Kind};
use super::program::compile;
use crate::env::Env;
use crate::project::Project;
use crate::toml::Value;
use std::path::Path;

fn uses(project: &Project, ty: &str) -> bool {
    let entries = project.toml.get("resources").into_iter().flatten();
    entries.filter_map(|e| e.value.get("type")).any(|t| matches!(t, Value::Str(s) if s == ty))
}

// Err: program używa czegoś, czego ten kompilator jeszcze nie umie, albo pliku nie da się zapisać.
pub fn build(project: &Project, env: &Env, res: &[String], fakes: &[String], exe: &Path) -> Result<(), String> {
    let mut p = compile(project, env, res, fakes, true)?;
    // Pełny szablon ma `std` z wątkami i siecią; reszcie programów wystarcza mały.
    let full = ["Server", "Files", "ExecutableFiles"].iter().any(|t| uses(project, t));
    let kind = if full { Kind::Full } else { Kind::Mini };
    if p.ones > image::ONES {
        return Err("za dużo wariantów bez pól".into());
    }
    let base = image::code_base(kind);
    let data = base + (p.code.w.len() as u64 * 4).next_multiple_of(16);
    p.code.link(base, data, image::ones(kind), &|h| image::helper(kind, h))?;
    p.place();
    let ident = exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    image::write(exe, &image::link(kind, &p.bytes(), &p.data, &ident)?)
}
