use crate::{Program, Sources};
use serde_json::{Value, json};

impl Program {
    /// Report available mechanisms without executing code or assuming proof.
    /// Use the same sources that were passed to check.
    pub fn verification(&self, sources: &Sources) -> Value {
        let mut requirements = vec![];
        for (name, f) in &self.0 {
            for (index, (post, e)) in f.contracts.iter().enumerate() {
                let kind = if f.constructor {
                    "invariant"
                } else if *post {
                    "ensures"
                } else {
                    "requires"
                };
                requirements.push(json!({
                    "requirementId": format!("{name}.{}", index + 1),
                    "symbol": name,
                    "kind": kind,
                    "condition": sources.snippet(e.span),
                    "specification": sources.location(e.span),
                    "implementation": sources.location(f.sig.span),
                    "evidence": [
                        {"mechanism": "type and purity checks", "result": "StaticChecked"},
                        {"mechanism": "interpreter guard", "result": "RuntimeEnforced"},
                        {"mechanism": "formal proof", "result": "Unknown"}
                    ],
                    "limitations": ["Only executed calls are guarded", "No solver backend"],
                    "assumptions": ["Execution uses the checked interpreter"]
                }))
            }
        }
        json!({
            "schemaVersion": 1,
            "staticChecks": "StaticChecked",
            "checks": ["binding", "types", "effects"],
            "formalVerification": "Unknown",
            "solverAvailable": false,
            "missingProofs": requirements.len(),
            "requirements": requirements
        })
    }
}
