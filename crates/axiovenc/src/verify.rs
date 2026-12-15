use crate::{Program, Sources, Span, domain::Kind};
use serde_json::{Value, json};

struct Report<'a> {
    sources: &'a Sources,
    requirements: Vec<Value>,
    missing: usize,
}
impl Report<'_> {
    fn record(
        &mut self,
        name: &str,
        id: &str,
        kind: &str,
        span: Span,
        implementation: Span,
        mechanism: &str,
    ) {
        let structural = kind == "unchanged";
        let mut evidence =
            vec![json!({"mechanism":"type and purity checks","result":"StaticChecked"})];
        let limitations = if structural {
            evidence.push(json!({"mechanism":mechanism,"result":"StaticChecked"}));
            vec!["Immutable arguments only. No external storage guarantee"]
        } else {
            self.missing += 1;
            evidence.push(json!({"mechanism":mechanism,"result":"RuntimeEnforced"}));
            evidence.push(json!({"mechanism":"formal proof","result":"Unknown"}));
            vec!["Only executed paths are guarded", "No solver backend"]
        };
        self.requirements.push(json!({
            "requirementId":format!("{name}.{id}"),"symbol":name,"kind":kind,
            "condition":self.sources.snippet(span),
            "specification":self.sources.location(span),"implementation":self.sources.location(implementation),
            "evidence":evidence,"limitations":limitations,
            "assumptions":["Execution uses the checked interpreter"]
        }));
    }
}
impl Program {
    /// Report mechanisms without executing main or examples. Use the original source collection.
    pub fn verification(&self, sources: &Sources) -> Value {
        let mut report = Report {
            sources,
            requirements: vec![],
            missing: 0,
        };
        for (name, f) in &self.0.functions {
            for (index, (post, e)) in f.contracts.iter().enumerate() {
                let kind = if f.constructor {
                    "invariant"
                } else if *post {
                    "ensures"
                } else {
                    "requires"
                };
                report.record(
                    name,
                    &(index + 1).to_string(),
                    kind,
                    e.span,
                    f.sig.span,
                    "interpreter guard",
                );
            }
            for (index, (reason, e)) in f.branches.rejects.iter().enumerate() {
                report.record(
                    name,
                    &format!("reject.{}", index + 1),
                    "reject",
                    e.span,
                    reason.span,
                    &format!("ordered rejection as {name}Error.{}", reason.text),
                );
            }
            for (index, e) in f.branches.failure.iter().enumerate() {
                report.record(
                    name,
                    &format!("failure.{}", index + 1),
                    "failure",
                    e.span,
                    f.sig.span,
                    "rejection guard",
                );
            }
            for input in &f.branches.unchanged {
                report.record(
                    name,
                    &format!("unchanged.{}", input.text),
                    "unchanged",
                    input.span,
                    f.sig.span,
                    "immutable inputs and skipped implementation",
                );
            }
        }
        for (name, ty) in &self.0.domain.names {
            if let Some(Kind::Lifecycle(g)) = self.0.domain.kind(*ty) {
                for ((from, to), site) in &g.edges {
                    report.record(
                        name,
                        &format!("edge.{from}.{to}"),
                        "transition",
                        *site,
                        *site,
                        "validated state graph and runtime edge check",
                    )
                }
            }
            if let Some(Kind::Refined { checks, .. }) = self.0.domain.kind(*ty) {
                for (idx, c) in checks.iter().enumerate() {
                    report.record(
                        name,
                        &format!("constraint.{}", idx + 1),
                        "constraint",
                        c.span,
                        c.span,
                        "construction and arithmetic checks",
                    );
                }
            }
        }
        json!({
            "schemaVersion": 1,"staticChecks": "StaticChecked",
            "checks": ["binding", "types", "effects"],
            "formalVerification": "Unknown","solverAvailable": false,
            "missingProofs": report.missing,"requirements":report.requirements,
            "examplesDeclared":self.0.cases.len()
        })
    }
}
