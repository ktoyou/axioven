//! Lifecycle values can only originate at the initial state or a checked edge.
use crate::{
    Result, Span,
    domain::Kind,
    error,
    ir::Ty,
    sema::Checker,
    tree::{Expr, Node},
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug)]
pub struct Lifecycle {
    pub initial: String,
    pub states: BTreeSet<String>,
    pub edges: BTreeMap<(String, String), Span>,
    pub terminal: BTreeSet<String>,
}
pub fn invalid(span: Span, message: impl Into<String>) -> Box<crate::Diagnostic> {
    error("E2501", "lifecycle", span, message)
}
impl Lifecycle {
    pub fn validate(&self, s: Span) -> Result<()> {
        let mut next: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for ((from, to), at) in &self.edges {
            if self.terminal.contains(from) {
                return Err(invalid(
                    *at,
                    format!("Terminal state {from} has an outgoing edge"),
                ));
            }
            next.entry(from).or_default().push(to)
        }
        let mut stack = vec![self.initial.as_str()];
        let mut visited = BTreeSet::new();
        while let Some(n) = stack.pop() {
            if !visited.insert(n) {
                continue;
            }
            if let Some(targets) = next.get(n) {
                stack.extend(targets)
            } else if !self.terminal.contains(n) {
                return Err(invalid(
                    s,
                    format!("State {n} has no successor and is not terminal"),
                ));
            }
        }
        if let Some(n) = self.states.iter().find(|n| !visited.contains(n.as_str())) {
            return Err(invalid(s, format!("Unreachable state {n}")));
        }
        Ok(())
    }
    pub fn allows(&self, from: &str, to: &str) -> bool {
        self.edges.contains_key(&(from.into(), to.into()))
    }
}
impl Checker<'_> {
    pub fn lifecycle(&self, op: &str, mut args: Vec<Expr>, s: Span) -> Result<Expr<Ty>> {
        let domain = &self.types.domain;
        if op == "initial" {
            let [
                Expr {
                    node: Node::Name(name),
                    ..
                },
            ] = args.as_slice()
            else {
                return Err(invalid(s, "Expected initial(LifecycleName)"));
            };
            let Some(&ty) = domain.names.get(name) else {
                return Err(invalid(s, format!("Unknown lifecycle {name}")));
            };
            let Some(Kind::Lifecycle(graph)) = domain.kind(ty) else {
                return Err(invalid(s, "Expected lifecycle type"));
            };
            return Ok(Expr {
                span: s,
                ty,
                node: Node::Variant(format!("{name}.{}", graph.initial)),
            });
        }
        if args.len() != 2 {
            return Err(invalid(s, "Expected transition(value, State)"));
        }
        let Some(Expr {
            node: Node::Name(target),
            ..
        }) = args.pop()
        else {
            return Err(invalid(s, "Expected a target state identifier"));
        };
        let base = self.expr(
            args.pop()
                .ok_or_else(|| invalid(s, "Missing lifecycle value"))?,
        )?;
        let Some(Kind::Lifecycle(graph)) = domain.kind(base.ty) else {
            return Err(invalid(s, "Expected a lifecycle value"));
        };
        if !graph.states.contains(&target) {
            return Err(invalid(s, format!("Unknown state {target}")));
        }
        let known = match &base.node {
            Node::Variant(n) => n.rsplit('.').next(),
            Node::Transition(_, n) => Some(n.as_str()),
            _ => None,
        };
        if let Some(from) = known
            && !graph.allows(from, &target)
        {
            return Err(invalid(
                s,
                format!("Forbidden transition {from} -> {target}"),
            ));
        }
        Ok(Expr {
            span: s,
            ty: base.ty,
            node: Node::Transition(Box::new(base), target),
        })
    }
}
