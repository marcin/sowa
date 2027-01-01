// Drogi przez blok, na których nie ma `return`. Używa tego sowa check.
//
// always_returns w codegen_rs.rs odpowiada na podobne pytanie, ale decyduje o zapisie programu w Ruście, więc
// nie zna `while true`.

use crate::ast::{ExprKind, Stmt};

// Ostatnie instrukcje dróg, które kończą się bez `return`. Pusta lista: blok zawsze kończy się przez `return`.
pub fn open_ends(b: &[Stmt]) -> Vec<&Stmt> {
    let mut out = vec![];
    for s in b {
        out = ends(s);
        // Dalej program już nie dojdzie.
        if out.is_empty() {
            break;
        }
    }
    out
}

fn ends(s: &Stmt) -> Vec<&Stmt> {
    match s {
        Stmt::Return { .. } => vec![],
        Stmt::If { then, els: Some(e), .. } => [open_ends(then), open_ends(e)].concat(),
        Stmt::Match { arms, .. } => arms.iter().flat_map(|a| open_ends(&a.body)).collect(),
        // Pętli nie da się przerwać, więc z tej wychodzi tylko `return`.
        Stmt::While { cond, .. } if matches!(cond.kind, ExprKind::Bool(true)) => vec![],
        _ => vec![s],
    }
}

// Czy gdzieś w bloku jest `return` z wartością.
pub fn returns_value(b: &[Stmt]) -> bool {
    b.iter().any(|s| match s {
        Stmt::Return { expr, .. } => expr.is_some(),
        Stmt::If { then, els, .. } => returns_value(then) || els.as_deref().is_some_and(returns_value),
        Stmt::For { body, .. } | Stmt::While { body, .. } => returns_value(body),
        Stmt::Match { arms, .. } => arms.iter().any(|a| returns_value(&a.body)),
        _ => false,
    })
}
