//! Join real verification evidence, conservative dependencies and per-case observations.
use crate::{
    USAGE,
    agent::{self, Response, Snapshot, rows},
    issue, string,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write,
    path::Path,
};

#[derive(Default)]
pub struct Options {
    tests: bool,
    z3: bool,
    strict: bool,
}

fn related(graph: &Value) -> BTreeMap<&str, BTreeSet<&str>> {
    let mut result = BTreeMap::<_, BTreeSet<_>>::new();
    let mut cache = BTreeMap::new();
    for test in rows(graph, "tests") {
        for name in rows(test, "uses").iter().map(string) {
            let closure = cache
                .entry(name)
                .or_insert_with(|| agent::walk(graph, name, false));
            for &id in closure.keys() {
                result.entry(id).or_default().insert(string(&test["id"]));
            }
        }
    }
    result
}

fn test_report(snapshot: &Snapshot, execute: bool) -> Response {
    if !execute {
        return Ok(json!({"executed":false,"cases":rows(&snapshot.graph,"tests")}));
    }
    let mut suite = snapshot
        .program
        .observed_tests(&snapshot.sources)
        .map_err(|e| e.json(&snapshot.sources))?;
    suite["executed"] = json!(true);
    for case in suite["cases"].as_array_mut().into_iter().flatten() {
        case["id"] = json!(format!(
            "{}::{}",
            string(&case["operation"]),
            string(&case["case"])
        ));
        if let Some(error) = case["diagnostic"].as_object_mut() {
            // An expected expression may contain test-only source values.
            error.remove("condition");
        }
    }
    Ok(suite)
}

pub fn report(snapshot: &Snapshot, options: Options) -> Response {
    let mut report = if options.z3 {
        snapshot.program.verification_with_z3(&snapshot.sources)
    } else {
        snapshot.program.verification(&snapshot.sources)
    };
    let mut suite = test_report(snapshot, options.tests)?;
    let symbols = rows(&snapshot.graph, "symbols")
        .iter()
        .map(|s| (string(&s["id"]), s))
        .collect::<BTreeMap<_, _>>();
    let candidates = related(&snapshot.graph);
    let mut by_case = BTreeMap::<String, Vec<String>>::new();
    let mut unknown = vec![];
    let mut violated = vec![];
    let mut unobserved = vec![];
    let mut unrelated = vec![];
    for row in report["requirements"].as_array_mut().into_iter().flatten() {
        let id = string(&row["requirementId"]).to_owned();
        let symbol = string(&row["symbol"]).to_owned();
        if let Some(owner) = symbols.get(symbol.as_str()) {
            row["declaration"] = owner["declaration"].clone();
            row["boundImplementation"] = owner["implementation"].clone();
        }
        let related = candidates.get(symbol.as_str()).cloned().unwrap_or_default();
        if related.is_empty() {
            unrelated.push(id.clone());
        }
        row["relatedTests"] = json!(related);
        let mut observed = vec![];
        if !matches!(string(&row["kind"]), "unchanged" | "loopProgress") {
            let site = if row["kind"] == "transitionSite" {
                &row["implementation"]
            } else {
                &row["specification"]
            };
            for test in rows(&suite, "cases") {
                if rows(test, "observed").contains(site) {
                    let name = string(&test["id"]);
                    observed.push(name);
                    by_case.entry(name.into()).or_default().push(id.clone());
                }
            }
            if options.tests && observed.is_empty() {
                unobserved.push(id.clone());
            }
        }
        row["observedBy"] = json!(observed);
        if row["kind"] != "unchanged" && row["formalVerification"].is_null() {
            row["formalVerification"] = json!("Unknown");
        }
        match string(&row["formalVerification"]) {
            "Unknown" => unknown.push(id),
            "Violated" => violated.push(id),
            _ => (),
        }
    }
    for case in suite["cases"].as_array_mut().into_iter().flatten() {
        let ids = by_case.remove(string(&case["id"])).unwrap_or_default();
        if let Some(map) = case.as_object_mut() {
            map.remove("observed");
        }
        case["observedRequirements"] = json!(ids);
    }
    let test_failure = options.tests && (suite["failed"] != 0 || suite["total"] == 0);
    let strict_failure = options.strict && report["missingProofs"] != 0;
    let failed = test_failure || strict_failure || !violated.is_empty();
    report["status"] = json!(if failed { "Failed" } else { "Completed" });
    report["tests"] = suite;
    report["strict"] = json!(options.strict);
    report["strictFailed"] = json!(strict_failure);
    report["gaps"] = json!({"unproved":unknown,"violated":violated,"withoutRelatedCase":unrelated,
        "unobserved":options.tests.then_some(unobserved)});
    report["observationScope"] = json!(
        "Reached checks during the operation, excluding fixture setup and expectations. A guard may evaluate to false."
    );
    Ok(report)
}

pub fn command(args: &[String], out: &mut impl Write) -> Result<bool, Value> {
    let mut options = Options::default();
    let mut args = agent::arguments(args).iter();
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--tests" if !options.tests => options.tests = true,
            "--strict" if !options.strict => options.strict = true,
            "--solver" if !options.z3 && args.next().is_some_and(|s| s == "z3") => {
                options.z3 = true
            }
            _ => return Err(issue(USAGE)),
        }
    }
    let result = report(&Snapshot::load(Path::new("."))?, options)?;
    writeln!(out, "{result}").map_err(issue)?;
    Ok(result["status"] == "Completed")
}
