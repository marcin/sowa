// Własny generator kodu: program w Sowie staje się plikiem wykonywalnym bez rustc i bez linkera.

pub mod arm;
pub mod build;
pub mod call;
mod choose;
pub mod data;
pub mod expr;
pub mod flow;
pub mod func;
pub mod image;
mod inline;
pub mod ir;
pub mod jit;
pub mod lower;
pub mod opt;
mod reuse;
pub mod program;
pub mod sha;
