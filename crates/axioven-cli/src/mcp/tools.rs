//! This is the entire MCP allowlist. No tool forwards commands or chooses a project directory.
use super::{invalid, only};
use crate::{
    agent::{self, Response, Snapshot},
    audit, changes, strict_verification,
};
use serde_json::{Value, json};
use std::path::Path;

const TOOLS: &[(&str, &str)] = &[
    (
        "graph",
        "List the qualified project graph, package dependencies and checked requirements.",
    ),
    (
        "context",
        "Read project context or select one symbol and its references.",
    ),
    (
        "constraints",
        "Read the selected symbol's contracts, types, permissions, policy and tests.",
    ),
    (
        "impact",
        "Find possible dependents, requirements and tests for a symbol.",
    ),
    (
        "diagnostics",
        "Check the project and return located diagnostics and recovery guidance.",
    ),
    (
        "audit",
        "Trace requirements and evidence gaps offline without running cases or a solver.",
    ),
    (
        "verify",
        "Read offline verification evidence. Strict mode fails on missing proofs.",
    ),
    (
        "spec_diff",
        "Compare an in-memory candidate to the project. Text replaces a whole document. Null deletes it in memory.",
    ),
    (
        "spec_propose",
        "Prepare a review report for a candidate. No edits are applied. Keep secrets out of the reason.",
    ),
];

fn schema(name: &str) -> Value {
    let mut properties = json!({});
    let mut required = json!([]);
    match name {
        "context" | "impact" | "constraints" => {
            properties["symbol"] = json!({"type":"string","minLength":1,"description":"Qualified symbol id or unique short name"});
            if name != "context" {
                required = json!(["symbol"]);
            }
        }
        "verify" => properties["strict"] = json!({"type":"boolean","default":false}),
        "spec_diff" | "spec_propose" => {
            required = json!(["changes"]);
            properties["baseDigest"] = json!({"type":"string","description":"Optional digest from the current project context"});
            properties["changes"] = json!({"type":"array","minItems":1,"maxItems":128,
                "items":{"type":"object","additionalProperties":false,"required":["path","text"],
                    "properties":{"path":{"type":"string","description":"Normalized root src or specs path"},
                        "text":{"type":["string","null"]}}}});
            if name == "spec_propose" {
                properties["reason"] = json!({"type":"string","minLength":1});
            }
        }
        _ => (),
    }
    json!({"type":"object","properties":properties,"required":required,"additionalProperties":false})
}
pub(super) fn list() -> Value {
    let tools=TOOLS.iter().map(|(name,description)|json!({
        "name":format!("axioven_{name}"),"description":description,"inputSchema":schema(name),
        "annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}
    })).collect::<Vec<_>>();
    json!({"tools":tools})
}

fn execute(name: &str, args: &Value) -> Response {
    let root = Path::new(".");
    let bad = || {
        agent::error(
            "E6404",
            "Arguments must match this tool's inputSchema in tools/list",
        )
    };
    let keys = match name {
        "spec_diff" => &["changes", "baseDigest"][..],
        "spec_propose" => &["changes", "baseDigest", "reason"],
        "context" | "constraints" | "impact" => &["symbol"],
        "verify" => &["strict"],
        _ => &[],
    };
    if !only(args, keys) {
        return Err(bad());
    }
    let selector = args
        .get("symbol")
        .map(|v| v.as_str().filter(|s| !s.trim().is_empty()).ok_or_else(bad))
        .transpose()?;
    if matches!(name, "impact" | "constraints") && selector.is_none() {
        return Err(bad());
    }
    if name == "diagnostics" {
        return Ok(agent::diagnostics(root));
    }
    let snapshot = Snapshot::load(root).map_err(|mut e| {
        if matches!(name, "spec_diff" | "spec_propose") {
            e["revision"] = json!("base");
        }
        e
    })?;
    match name {
        "audit" => audit::report(&snapshot, audit::Options::default()),
        "verify" => {
            let strict = args
                .get("strict")
                .map(|v| v.as_bool().ok_or_else(bad))
                .transpose()?
                .unwrap_or(false);
            let mut report = snapshot.program.verification(&snapshot.sources);
            strict_verification(&mut report, strict);
            Ok(report)
        }
        "spec_diff" | "spec_propose" => {
            let input = changes::Candidate::parse(args.to_string().as_bytes())?;
            changes::candidate(&snapshot, input, name == "spec_propose")
        }
        _ => agent::query(&snapshot.graph, name, selector),
    }
}
pub(super) fn call(params: &Value) -> Response {
    if !only(params, &["name", "arguments", "_meta"]) {
        return Err(invalid());
    }
    let name = params["name"]
        .as_str()
        .and_then(|s| s.strip_prefix("axioven_"))
        .filter(|s| TOOLS.iter().any(|(name, _)| name == s))
        .ok_or_else(invalid)?;
    let empty = json!({});
    let args = params.get("arguments").unwrap_or(&empty);
    if !args.is_object() {
        return Err(invalid());
    }
    let (report, failed) = match execute(name, args) {
        Err(e) => (agent::diagnostic(e), true),
        Ok(r) => {
            let failed = r["status"] == "Invalid"
                || r["status"] == "Failed"
                || r["strictFailed"] == true
                || r["formalVerification"] == "Violated";
            (r, failed)
        }
    };
    Ok(
        json!({"isError":failed,"content":[{"type":"text","text":report.to_string()}],"structuredContent":report}),
    )
}
