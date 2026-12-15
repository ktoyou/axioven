//! Axioven compiler and checked interpreter.
#![forbid(unsafe_code)]
mod lexer;
mod source;
pub use source::{Diagnostic, Sources};
use source::{Result, Span, error};
mod ir;
mod parser;
mod sema;
mod tree;
pub use ir::Program;
mod binding;
mod declarative;
mod effects;
pub use effects::check;
mod runtime;
mod verify;
