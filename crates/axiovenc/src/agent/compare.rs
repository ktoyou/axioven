//! Location-free structured keys stay private. A difference never serializes a body or fixture.
use super::Index;
use crate::{
    Program,
    domain::Kind,
    effects,
    ir::Ty,
    tree::{Expr, Node, Stmt},
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

type Key = (String, &'static str, String);
type Facts = BTreeMap<Key, Value>;

impl Index<'_> {
    fn type_key(&self, ty: Ty) -> String {
        if let Some((name, args)) = self.program.0.applications.get(&ty) {
            let args = args
                .iter()
                .map(|&t| self.type_key(t))
                .collect::<Vec<_>>()
                .join(",");
            format!("{name}<{args}>")
        } else {
            self.owners
                .get(&ty)
                .map_or_else(|| format!("{ty:?}"), |n| n.to_string())
        }
    }

    // Prefix encoding with explicit arities. Flat keys keep comparisons independent of nesting.
    fn expr(&self, e: &Expr<Ty>, out: &mut Vec<String>) {
        out.push(self.type_key(e.ty));
        let one = |tag: String, a: &Expr<Ty>, out: &mut Vec<String>| {
            out.push(tag);
            self.expr(a, out);
        };
        match &e.node {
            Node::Int(n) => out.push(format!("int {n}")),
            Node::Decimal(n) => out.push(format!("decimal {}", n.0)),
            Node::Bool(n) => out.push(format!("bool {n}")),
            Node::Variant(n) => out.push(format!("variant {n}")),
            Node::Name(n) => out.push(format!("name {n}")),
            Node::Str(s) => out.push(format!("string {s}")),
            Node::Field(a, n) => one(format!("field {n}"), a, out),
            Node::Ascribe(t, a) => one(format!("as {}", t.text), a, out),
            Node::Wrap(a) => one("wrap".into(), a, out),
            Node::InState(a, t) => one(format!("state {}", t.text), a, out),
            Node::Transition(a, t) => one(format!("transition {t}"), a, out),
            Node::Unary(op, a) => one(format!("unary {op:?}"), a, out),
            Node::Tag(name, Some(a)) => one(format!("tag {name} 1"), a, out),
            Node::Tag(name, None) => out.push(format!("tag {name} 0")),
            Node::Binary(op, a, b) => {
                one(format!("binary {op:?}"), a, out);
                self.expr(b, out);
            }
            Node::PrefixCount(a, b) => {
                one("prefix".into(), a, out);
                self.expr(b, out);
            }
            Node::List(items) | Node::Call(_, items) => {
                out.push(if let Node::Call(n, _) = &e.node {
                    format!("call {n} {}", items.len())
                } else {
                    format!("list {}", items.len())
                });
                for arg in items {
                    self.expr(arg, out);
                }
            }
            Node::Match(subject, arms) => {
                one(format!("match {}", arms.len()), subject, out);
                for arm in arms {
                    out.push(arm.label.text.clone());
                    out.push(
                        arm.binding
                            .as_ref()
                            .map(|t| t.text.clone())
                            .unwrap_or_default(),
                    );
                    self.expr(&arm.value, out);
                }
            }
        }
    }

    fn predicate(&self, e: &Expr<Ty>) -> Vec<String> {
        let mut result = Vec::new();
        self.expr(e, &mut result);
        result
    }

    fn block(&self, body: &[Stmt<Ty>], out: &mut Vec<String>) {
        out.push(format!("block {}", body.len()));
        for stmt in body {
            match stmt {
                Stmt::Let(name, e) => {
                    out.push(format!("let {}", name.text));
                    self.expr(e, out);
                }
                Stmt::Eval(e) => {
                    out.push("eval".into());
                    self.expr(e, out);
                }
                Stmt::Return(_, None) => out.push("unit".into()),
                Stmt::Return(_, Some(e)) => {
                    out.push("return".into());
                    self.expr(e, out);
                }
                Stmt::If(test, yes, no) => {
                    out.push("if".into());
                    self.expr(test, out);
                    self.block(yes, out);
                    self.block(no, out);
                }
                Stmt::For(l) => {
                    out.push(format!(
                        "for {} {:?}",
                        l.item.text,
                        l.cursor.as_ref().map(|c| &c.text)
                    ));
                    self.expr(&l.list, out);
                    self.block(&l.body, out);
                }
            }
        }
    }

    fn facts(&self) -> Facts {
        let mut facts = Facts::new();
        let typed = &self.program.0;
        for (name, entry) in &self.entries {
            let mut add = |facet, key: String, value: Value| {
                facts.insert((name.clone(), facet, key), value);
            };
            add(
                "signature",
                String::new(),
                json!([entry.category, entry.signature]),
            );
            add("visibility", String::new(), json!(entry.public));
            add("effects", String::new(), json!(entry.effects));
            if let Some(f) = typed.functions.get(name) {
                if !f.constructor {
                    let mut body = vec![];
                    self.block(&f.body, &mut body);
                    if entry.category == "concept" {
                        add("meaning", String::new(), json!(body));
                    } else {
                        add("implementation", String::new(), json!(body));
                        add("provider", String::new(), json!(self.module(f.sig.span)));
                    }
                }
                for (i, (post, e)) in f.contracts.iter().enumerate() {
                    add(
                        "contract",
                        format!("{name}.{}", i + 1),
                        json!([post, self.predicate(e)]),
                    );
                }
                for (i, (reason, e)) in f.branches.rejects.iter().enumerate() {
                    add(
                        "contract",
                        format!("{name}.reject.{}", i + 1),
                        json!([reason.text, self.predicate(e)]),
                    );
                }
                for (i, e) in f.branches.failure.iter().enumerate() {
                    add(
                        "contract",
                        format!("{name}.failure.{}", i + 1),
                        json!(self.predicate(e)),
                    );
                }
                for input in &f.branches.unchanged {
                    add(
                        "contract",
                        format!("{name}.unchanged.{}", input.text),
                        json!(true),
                    );
                }
                let mut ordinal = 0;
                effects::loops(&f.body, &mut |l| {
                    ordinal += 1;
                    for (i, pred) in l.invariants.iter().enumerate() {
                        add(
                            "loopInvariant",
                            format!("{name}.loop.{ordinal}.invariant.{}", i + 1),
                            json!(self.predicate(pred)),
                        );
                    }
                });
            }
            match typed
                .domain
                .names
                .get(name)
                .and_then(|ty| typed.domain.kind(*ty))
            {
                Some(Kind::Refined { checks, .. }) => {
                    for (i, rule) in checks.iter().enumerate() {
                        add(
                            "contract",
                            format!("{name}.constraint.{}", i + 1),
                            json!(format!("{:?}", rule.kind)),
                        );
                    }
                }
                Some(Kind::Lifecycle(g)) => {
                    for (from, to) in g.edges.keys() {
                        add("contract", format!("{name}.edge.{from}.{to}"), json!(true));
                    }
                }
                _ => (),
            }
        }
        for case in &typed.cases {
            let name = &case.operation.text;
            let given = case
                .given
                .iter()
                .map(|(n, e)| (&n.text, self.predicate(e)))
                .collect::<Vec<_>>();
            let expected = case
                .expected
                .iter()
                .map(|e| self.predicate(e))
                .collect::<Vec<_>>();
            let unchanged = case.unchanged.iter().map(|t| &t.text).collect::<Vec<_>>();
            facts.insert(
                (name.clone(), "case", format!("{name}::{}", case.name.text)),
                json!([
                    given,
                    expected,
                    case.rejection.as_ref().map(|r| &r.text),
                    unchanged,
                    self.module(case.name.span)
                ]),
            );
        }
        facts
    }
}

impl Program {
    /// Compare resolved structure across two checked programs, independent of spans and type indices.
    /// Returned descriptors contain only identifiers. No evaluation or equivalence proof is performed.
    pub fn semantic_changes(&self, candidate: &Program) -> Vec<Value> {
        let before = Index::new(self).facts();
        let after = Index::new(candidate).facts();
        let mut changes = vec![];
        for key in before.keys().chain(after.keys()).collect::<BTreeSet<_>>() {
            let change = match (before.get(key), after.get(key)) {
                (Some(a), Some(b)) if a == b => continue,
                (None, _) => "Added",
                (_, None) => "Removed",
                _ => "Modified",
            };
            let (symbol, facet, detail) = key;
            changes.push(json!({"symbol":symbol,"facet":facet,"key":detail,"change":change}));
        }
        changes
    }
}
