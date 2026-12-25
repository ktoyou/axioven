use crate::{USAGE, issue, load, project};
use axioven_http::rest::Plan;
use serde_json::Value;
use std::{io::Write, path::Path, sync::Arc};

pub fn command(args: &[String], out: &mut impl Write) -> Result<bool, Value> {
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let (listen, file) = match args.as_slice() {
        ["check" | "openapi"] => (None, None),
        ["serve", address] => (Some(*address), None),
        ["serve", address, "--database", file] if !file.is_empty() => {
            (Some(*address), Some(Path::new(file)))
        }
        _ => return Err(issue(USAGE)),
    };
    let sources = load()?;
    let program = Arc::new(axiovenc::check(&sources).map_err(|e| e.json(&sources))?);
    let text = project::read_text(Path::new("rest.axv"), project::MANIFEST_BYTES).map_err(issue)?;
    let plan = Plan::check(&text, &program).map_err(issue)?;
    if let Some(address) = listen {
        if !address
            .parse::<std::net::SocketAddr>()
            .is_ok_and(|a| a.ip().is_loopback())
        {
            return Err(issue("Expected a numeric loopback address"));
        }
        axioven_http::run_rest(address, plan.bind(file).map_err(issue)?).map_err(issue)?;
    } else if args[0] == "openapi" {
        writeln!(out, "{}", plan.openapi()).map_err(issue)?;
    } else {
        writeln!(out, "REST routes checked").map_err(issue)?;
    }
    Ok(true)
}
