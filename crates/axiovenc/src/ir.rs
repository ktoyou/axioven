use crate::{
    Span,
    tree::{Expr, Stmt},
};
use std::collections::BTreeMap;
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ty {
    Int,
    Decimal,
    Named(usize),
    Applied(usize),
    Param(usize),
    ConsoleWriter,
    Bool,
    String,
    Unit,
    Entity(usize),
}
#[derive(Debug, Clone)]
pub struct Signature {
    pub generics: Vec<crate::lexer::Token>,
    pub params: Vec<(String, Ty)>,
    pub output: Ty,
    pub span: Span,
    pub console: bool,
}
#[derive(Debug)]
pub struct Function {
    pub constructor: bool,
    pub branches: crate::domain::Branches<Ty>,
    pub sig: Signature,
    pub spec: Option<Span>,
    pub contracts: Vec<(bool, Expr<Ty>)>,
    pub body: Vec<Stmt<Ty>>,
}
#[derive(Debug)]
pub(crate) struct TypedModule {
    pub units: Vec<crate::agent::Unit>,
    pub applications: BTreeMap<Ty, (String, Vec<Ty>)>,
    pub reference: Vec<crate::documentation::Entry>,
    pub public_specs: std::collections::BTreeSet<String>,
    pub protected: std::collections::BTreeSet<Ty>,
    pub architecture: Option<crate::modules::architecture::Evidence>,
    pub lists: BTreeMap<Ty, Ty>,
    pub functions: BTreeMap<String, Function>,
    pub domain: crate::domain::Domain,
    pub cases: Vec<crate::domain::Case<Ty>>,
}
/// A typed module that passed the effect and concept dependency checks.
#[derive(Debug)]
pub struct Program(pub(crate) TypedModule);

impl Program {
    /// Resolve a checked immutable layout without relying on type-name spelling.
    pub(crate) fn constructor(
        &self,
        ty: Ty,
    ) -> std::result::Result<(&str, &Function), &'static str> {
        self.0
            .functions
            .iter()
            .find(|(_, f)| f.constructor && f.sig.output == ty && f.sig.generics.is_empty())
            .map(|(n, f)| (n.as_str(), f))
            .ok_or("Unknown entity layout")
    }
}
