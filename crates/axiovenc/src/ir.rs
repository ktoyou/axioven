use crate::{
    Span,
    tree::{Expr, Stmt},
};
use std::collections::BTreeMap;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    Int,
    Bool,
    String,
    Unit,
    Entity(usize),
}
#[derive(Debug, Clone)]
pub struct Signature {
    pub params: Vec<(String, Ty)>,
    pub output: Ty,
    pub span: Span,
    pub console: bool,
}
#[derive(Debug)]
pub struct Function {
    pub constructor: bool,
    pub sig: Signature,
    pub spec: Option<Span>,
    pub contracts: Vec<(bool, Expr<Ty>)>,
    pub body: Vec<Stmt<Ty>>,
}
/// A statically checked program. Only the analysis pipeline constructs it.
#[derive(Debug)]
pub struct Program(pub(crate) BTreeMap<String, Function>);
