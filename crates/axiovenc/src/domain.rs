//! Nominal types and specification data collected before expression checking.
use crate::{Result, Span, error, ir::Ty, lexer::Token, tree::Expr};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug)]
pub struct Constraint {
    pub span: Span,
    pub kind: Bound,
}
#[derive(Debug)]
pub enum Bound {
    Minimum(i64),
    Maximum(i64),
    Precision(u32),
    Nonempty,
    Length(usize),
}
#[derive(Debug)]
pub enum Kind {
    Lifecycle(crate::lifecycle::Lifecycle),
    Enumeration(BTreeSet<String>),
    Refined { base: Ty, checks: Vec<Constraint> },
    Outcome { value: Ty, error: Ty },
}
#[derive(Default, Debug)]
pub struct Domain {
    pub names: BTreeMap<String, Ty>,
    pub kinds: Vec<Kind>,
    pub sites: Vec<Span>,
}
impl Domain {
    /// Stable model indices for finite nominal values, scoped to their type.
    pub fn labels(&self, ty: Ty) -> Option<&BTreeSet<String>> {
        match self.kind(ty)? {
            Kind::Lifecycle(graph) => Some(&graph.states),
            Kind::Enumeration(labels) => Some(labels),
            _ => None,
        }
    }

    pub fn register(&mut self, name: &Token, kind: Kind) -> Result<Ty> {
        if self.names.contains_key(&name.text)
            || matches!(
                name.text.as_str(),
                "Int"
                    | "String"
                    | "Decimal"
                    | "Bool"
                    | "Unit"
                    | "print"
                    | "Secret"
                    | "ConsoleWriter"
                    | "protect"
                    | "Option"
                    | "Result"
                    | "List"
            )
        {
            return Err(error(
                "E2002",
                "types",
                name.span,
                format!("Duplicate or reserved type {}", name.text),
            ));
        }
        let ty = Ty::Named(self.kinds.len());
        self.names.insert(name.text.clone(), ty);
        self.kinds.push(kind);
        self.sites.push(name.span);
        Ok(ty)
    }
    pub fn kind(&self, ty: Ty) -> Option<&Kind> {
        if let Ty::Named(i) = ty {
            self.kinds.get(i)
        } else {
            None
        }
    }
    pub fn base(&self, ty: Ty) -> Ty {
        match self.kind(ty) {
            Some(Kind::Refined { base, .. }) => *base,
            _ => ty,
        }
    }
}
#[derive(Debug)]
pub struct Branches<T> {
    pub rejects: Vec<(Token, Expr<T>)>,
    pub failure: Vec<Expr<T>>,
    pub unchanged: Vec<Token>,
}
impl<T> Default for Branches<T> {
    fn default() -> Self {
        Self {
            rejects: vec![],
            failure: vec![],
            unchanged: vec![],
        }
    }
}
#[derive(Debug)]
pub struct Case<T> {
    pub alias: String,
    pub operation: Token,
    pub name: Token,
    pub given: Vec<(Token, Expr<T>)>,
    pub expected: Vec<Expr<T>>,
    pub rejection: Option<Token>,
    pub unchanged: Vec<Token>,
}
#[derive(Default)]
pub struct Extras {
    pub units: Vec<crate::agent::Unit>,
    pub reference: Vec<crate::documentation::Entry>,
    pub public_specs: std::collections::BTreeSet<String>,
    pub domain: Domain,
    pub branches: BTreeMap<String, Branches<()>>,
    pub aliases: BTreeMap<String, String>,
    pub cases: Vec<Case<()>>,
}
