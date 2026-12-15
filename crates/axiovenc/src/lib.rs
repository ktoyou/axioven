//! Axioven compiler and checked interpreter.
#![forbid(unsafe_code)]
mod cases;
mod decimal;
mod domain;
mod lexer;
mod source;
pub use source::{Diagnostic, Sources};
use source::{Result, Span, error};
mod executable;
mod ir;
pub use executable::{CExport, Executable};
mod operator;
mod parser;
mod secrets;
mod sema;
mod tree;
pub use ir::Program;
mod binding;
mod declarative;
mod effects;
pub use effects::check;
mod generics;
mod lifecycle;
mod matching;
mod modules;
mod proof;
mod runtime;
mod verify;
