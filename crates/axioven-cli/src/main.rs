//! Project discovery, command dispatch and diagnostic presentation.
#![forbid(unsafe_code)]
mod build;
use axiovenc::{Sources, check};
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

const USAGE: &str = "axioven --version | new NAME | check [--format json] | build [--target native|wasm] [--output FILE] [--format json] | build --target c-lib --export NAME --output DIR [--format json] | run [--engine ir] | test [--format json] | verify [--solver z3] [--strict] [--format json]";
fn issue(message: impl ToString) -> Value {
    json!({"schemaVersion":1,"code":"E0001","phase":"project","severity":"error","message":message.to_string(),"location":null,"related":[],"details":{}})
}
fn create(name: &str) -> io::Result<()> {
    if name.is_empty()
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return Err(io::Error::other(
            "Use letters, digits, hyphens or underscores for the project name",
        ));
    }
    let root = Path::new(name);
    fs::create_dir(root)?;
    fs::create_dir(root.join("src"))?;
    fs::create_dir(root.join("specs"))?;
    fs::write(
        root.join("axioven.toml"),
        format!("[package]\nname = \"{name}\"\n"),
    )?;
    fs::write(
        root.join("src/main.axv"),
        "fn main() -> Unit effects [Console.Write] {\n    print(\"Hello, Axioven!\");\n}\n",
    )
}
// Keep traversal iterative and deterministic. Never follow directory links into cycles.
fn source_paths(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut pending = vec![root.to_owned()];
    let mut paths = Vec::new();
    while let Some(dir) = pending.pop() {
        let mut entries = fs::read_dir(dir)?.collect::<io::Result<Vec<_>>>()?;
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = entry.path();
            let kind = entry.file_type()?;
            if kind.is_dir() {
                pending.push(path)
            } else if kind.is_symlink() || path.extension().is_some_and(|x| x == "axv") {
                if !kind.is_file() {
                    return Err(io::Error::other(format!(
                        "Expected regular file at {}",
                        path.display()
                    )));
                }
                paths.push(path)
            }
        }
    }
    paths.sort();
    Ok(paths)
}
fn load() -> io::Result<Sources> {
    if !Path::new("axioven.toml").is_file() {
        return Err(io::Error::other(
            "Missing axioven.toml in working directory",
        ));
    }
    let mut sources = Sources::default();
    for dir in ["specs", "src"] {
        if dir == "specs" && !Path::new(dir).try_exists()? {
            continue;
        }
        for p in source_paths(Path::new(dir))? {
            let path = p
                .to_str()
                .ok_or_else(|| io::Error::other("Source path must be UTF-8"))?;
            if path.ends_with(".spec.axv") != (dir == "specs") {
                return Err(io::Error::other(format!(
                    "Wrong source directory for {path}"
                )));
            }
            let text =
                fs::read_to_string(&p).map_err(|e| io::Error::other(format!("{path}: {e}")))?;
            sources.add(path.into(), text)
        }
    }
    Ok(sources)
}
fn location(l: &Value) -> String {
    if let Some(file) = l["file"].as_str() {
        format!("{file}:{}:{}: ", l["line"], l["column"])
    } else {
        String::new()
    }
}
fn string(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn human(e: &Value) -> String {
    let mut s = format!(
        "{}error[{}] ({}): {}",
        location(&e["location"]),
        string(&e["code"]),
        string(&e["phase"]),
        string(&e["message"])
    );
    if let Some(sym) = e["symbol"].as_str() {
        s.push_str(&format!(" in {sym}"))
    }
    if let Some(condition) = e["condition"].as_str() {
        s.push_str(&format!("\n  {condition}"))
    }
    if let Some(origin) = e["details"]["origin"].as_str() {
        s.push_str(&format!(" via {origin}"))
    }
    if let Some(list) = e["related"].as_array() {
        for l in list {
            s.push_str(&format!("\n  {}related declaration or call", location(l)))
        }
    }
    if let Some(h) = e["help"].as_str() {
        s.push_str(&format!("\n  help: {h}"))
    }
    s
}
fn dispatch(args: &[String], json: bool) -> Result<bool, Value> {
    let mut out = io::stdout();
    let Some((cmd, rest)) = args.split_first() else {
        return Err(issue(USAGE));
    };
    match (cmd.as_str(), rest) {
        ("--version", []) => {
            writeln!(out, "axioven {}", env!("CARGO_PKG_VERSION")).map_err(issue)?
        }
        ("--help", []) => writeln!(out, "{USAGE}").map_err(issue)?,
        ("new", [name]) => create(name).map_err(issue)?,
        ("build", _) => {
            let report = build::build(rest)?;
            if json {
                writeln!(out, "{report}")
            } else {
                writeln!(
                    out,
                    "Built {} {}",
                    string(&report["target"]),
                    string(&report["artifact"])
                )
            }
            .map_err(issue)?
        }
        ("check" | "verify" | "run" | "test", _) => {
            let mut strict = false;
            let mut ir = false;
            let mut z3 = false;
            let mut format = false;
            let mut it = rest.iter();
            while let Some(flag) = it.next() {
                match flag.as_str() {
                    "--engine" if cmd == "run" && !ir && it.next().is_some_and(|s| s == "ir") => {
                        ir = true
                    }
                    "--format"
                        if !format && cmd != "run" && it.next().is_some_and(|s| s == "json") =>
                    {
                        format = true
                    }
                    "--solver"
                        if !z3 && cmd == "verify" && it.next().is_some_and(|s| s == "z3") =>
                    {
                        z3 = true
                    }
                    "--strict" if !strict && cmd == "verify" => strict = true,
                    _ => return Err(issue(USAGE)),
                }
            }
            let sources = load().map_err(issue)?;
            let p = check(&sources).map_err(|e| e.json(&sources))?;
            if cmd == "test" {
                let report = p.test(&sources).map_err(|e| e.json(&sources))?;
                if json {
                    writeln!(out, "{report}").map_err(issue)?
                } else {
                    if let Some(cases) = report["cases"].as_array() {
                        for case in cases {
                            writeln!(
                                out,
                                "{} {}.{}",
                                string(&case["status"]),
                                string(&case["operation"]),
                                string(&case["case"])
                            )
                            .map_err(issue)?;
                            if !case["diagnostic"].is_null() {
                                writeln!(out, "{}", human(&case["diagnostic"])).map_err(issue)?
                            }
                        }
                    }
                    writeln!(
                        out,
                        "{} cases, {} failed",
                        report["total"], report["failed"]
                    )
                    .map_err(issue)?
                }
                return Ok(report["failed"] == 0 && report["total"] != 0);
            } else if cmd == "run" {
                if ir {
                    p.executable().and_then(|code| code.run(&mut out))
                } else {
                    p.run(&mut out)
                }
                .map_err(|e| e.json(&sources))?
            } else if cmd == "check" {
                let architecture = p.architecture(&sources);
                if json {
                    let mut report =
                        json!({"schemaVersion":1,"diagnostics":[],"status":"StaticChecked"});
                    if let Some(policy) = architecture {
                        report["architecture"] = policy;
                    }
                    if let Some(evidence) = p.protected_values() {
                        report["protectedValues"] = evidence;
                    }
                    writeln!(out, "{report}")
                } else if let Some(policy) = architecture {
                    writeln!(
                        out,
                        "Static checks passed\nArchitecture {} passed",
                        string(&policy["name"])
                    )
                } else {
                    writeln!(out, "Static checks passed")
                }
                .map_err(issue)?
            } else {
                let mut report = if z3 {
                    p.verification_with_z3(&sources)
                } else {
                    p.verification(&sources)
                };
                let violation = report["formalVerification"] == "Violated";
                let failed = strict && report["missingProofs"] != 0;
                report["strict"] = json!(strict);
                report["strictFailed"] = json!(failed);
                if json {
                    writeln!(out, "{report}").map_err(issue)?
                } else {
                    writeln!(out,"StaticChecked — binding, types and effects\nFormal verification: {} ({})\nMissing proofs: {}",string(&report["formalVerification"]), if z3 {"z3"}else{"no solver"},report["missingProofs"]).map_err(issue)?;
                    if let Some(name) = report["architecture"]["name"].as_str() {
                        writeln!(out, "Architecture {name} passed").map_err(issue)?;
                    }
                    if report.get("protectedValues").is_some() {
                        writeln!(
                            out,
                            "StaticChecked — protected values cannot be printed or compared"
                        )
                        .map_err(issue)?;
                    }
                    if let Some(reason) = report["solverError"].as_str() {
                        writeln!(out, "Solver unavailable — {reason}").map_err(issue)?;
                    }
                    if let Some(items) = report["requirements"].as_array() {
                        for r in items {
                            let evidence = if r["kind"] == "unchanged" {
                                "StaticChecked for immutable inputs".to_owned()
                            } else if z3 && r["kind"] == "transition" {
                                format!("edge coverage {}", string(&r["formalVerification"]))
                            } else {
                                format!(
                                    "RuntimeEnforced on executed paths, proof {}",
                                    r["formalVerification"].as_str().unwrap_or("Unknown")
                                )
                            };
                            writeln!(
                                out,
                                "{}{} {} — {} [{evidence}]",
                                location(&r["specification"]),
                                string(&r["requirementId"]),
                                string(&r["kind"]),
                                string(&r["condition"])
                            )
                            .map_err(issue)?;
                            if z3 && let Some(scope) = r["proofScope"].as_str() {
                                writeln!(out, "  Scope — {scope}").map_err(issue)?;
                            }
                            if r["formalVerification"] == "Unknown" {
                                writeln!(out, "  {}", string(&r["limitations"][0]))
                                    .map_err(issue)?;
                            }
                            if r["kind"] == "transitionSite" && r["counterexample"].is_null() {
                                writeln!(
                                    out,
                                    "  {}step in {}",
                                    location(&r["implementation"]),
                                    string(&r["caller"])
                                )
                                .map_err(issue)?;
                            }
                            if let Some(w) = r.get("transitionWitness") {
                                writeln!(
                                    out,
                                    "  {}replayed {} -> {} in {} with {}",
                                    location(&w["call"]),
                                    string(&w["from"]),
                                    string(&w["to"]),
                                    string(&w["caller"]),
                                    w["callerInputs"]
                                )
                                .map_err(issue)?;
                            }
                            if let Some(reason) = r["reason"].as_str() {
                                writeln!(out, "  Guard {} — {reason}", r["guardIndex"])
                                    .map_err(issue)?;
                                if let Some(inputs) = r["selectionWitness"].get("inputs") {
                                    writeln!(out, "  Replayed first match — {inputs}")
                                        .map_err(issue)?;
                                }
                            }
                            let witness = &r["counterexample"];
                            if !witness.is_null() {
                                if let Some(index) = witness.get("index") {
                                    writeln!(
                                        out,
                                        "  Loop position {index} of {}",
                                        witness["length"]
                                    )
                                    .map_err(issue)?;
                                }
                                if r["implementation"] != witness["call"] {
                                    writeln!(
                                        out,
                                        "  {}implementation",
                                        location(&r["implementation"])
                                    )
                                    .map_err(issue)?;
                                }
                                if let Some(reason) = witness["reason"].as_str() {
                                    writeln!(
                                        out,
                                        "  {}first match {} — {reason}",
                                        location(&witness["guard"]),
                                        witness["guardIndex"]
                                    )
                                    .map_err(issue)?;
                                }
                                if !witness["call"].is_null() {
                                    writeln!(
                                        out,
                                        "  {}site in {}",
                                        location(&witness["call"]),
                                        string(&witness["caller"])
                                    )
                                    .map_err(issue)?;
                                }
                                if !witness["callerInputs"].is_null() {
                                    writeln!(
                                        out,
                                        "  Solver inputs to caller — {}",
                                        witness["callerInputs"]
                                    )
                                    .map_err(issue)?;
                                }
                                writeln!(
                                    out,
                                    "  Replayed counterexample [{}] {}",
                                    string(&witness["code"]),
                                    witness["inputs"]
                                )
                                .map_err(issue)?;
                                if !witness["result"].is_null() {
                                    writeln!(out, "  result = {}", witness["result"])
                                        .map_err(issue)?
                                }
                                if !witness["trap"].is_null() {
                                    writeln!(out, "  {}", human(&witness["trap"])).map_err(issue)?
                                }
                            }
                        }
                    }
                    if failed {
                        writeln!(out, "Strict verification failed because proofs are missing")
                            .map_err(issue)?
                    }
                }
                return Ok(!failed && !violation);
            }
        }
        _ => return Err(issue(USAGE)),
    }
    Ok(true)
}
fn main() -> ExitCode {
    let Some(args) = env::args_os()
        .skip(1)
        .map(|a| a.into_string().ok())
        .collect::<Option<Vec<_>>>()
    else {
        let _ = writeln!(io::stderr(), "Arguments must be UTF-8");
        return ExitCode::FAILURE;
    };
    let json = args.windows(2).any(|w| w == ["--format", "json"]);
    match dispatch(&args, json) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            if json {
                let _ = writeln!(io::stdout(), "{e}");
            } else {
                let _ = writeln!(io::stderr(), "{}", human(&e));
            }
            ExitCode::FAILURE
        }
    }
}
