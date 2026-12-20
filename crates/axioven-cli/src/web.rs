//! Explicit web commands keep credentials outside the project snapshot.
use crate::{USAGE, issue, load, project};
use axioven_http::web::{Plan, user_record};
use serde_json::Value;
use std::{
    io::{self, IsTerminal, Read, Write},
    path::Path,
    sync::Arc,
};

pub fn command(args: &[String], out: &mut impl Write) -> Result<bool, Value> {
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let (listen, users) = match args.as_slice() {
        ["user", user, role] | ["user", user, role, "--blocked"] => {
            if io::stdin().is_terminal() {
                return Err(issue("Pipe a password on stdin to avoid terminal echo"));
            }
            let mut secret = Vec::new();
            io::stdin()
                .take(1027)
                .read_to_end(&mut secret)
                .map_err(issue)?;
            if secret.last() == Some(&b'\n') {
                secret.pop();
                if secret.last() == Some(&b'\r') {
                    secret.pop();
                }
            }
            if std::str::from_utf8(&secret).is_err() {
                return Err(issue("Expected a UTF-8 password"));
            }
            let record = user_record(user, role, args.len() == 4, &secret).map_err(issue)?;
            writeln!(out, "{record}").map_err(issue)?;
            return Ok(true);
        }
        ["check"] => (None, None),
        ["serve", addr] => (Some(*addr), None),
        ["serve", addr, "--users", file] => (Some(*addr), Some(*file)),
        _ => return Err(issue(USAGE)),
    };
    let sources = load()?;
    let program = Arc::new(axiovenc::check(&sources).map_err(|e| e.json(&sources))?);
    let text = project::read_text(Path::new("web.axv"), project::MANIFEST_BYTES).map_err(issue)?;
    let plan = Plan::check(&text, &program).map_err(issue)?;
    if let Some(address) = listen {
        let records = users
            .map(|file| {
                project::read_text(Path::new(file), project::MANIFEST_BYTES)
                    .map_err(|_| issue("Could not read the private user file"))
            })
            .transpose()?;
        let web = plan.bind(records.as_deref()).map_err(issue)?;
        axioven_http::run_web(address, web).map_err(issue)?;
    } else {
        writeln!(out, "Web routes checked").map_err(issue)?;
    }
    Ok(true)
}
