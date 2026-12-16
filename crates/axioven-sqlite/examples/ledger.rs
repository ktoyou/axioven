//! Run a transaction against an explicitly initialized demonstration ledger.
#![forbid(unsafe_code)]
mod common;
use axioven_app::BODY_LIMIT;
use axioven_sqlite::Database;
use std::{
    io::{self, Read},
    process::ExitCode,
};

fn main() -> Result<ExitCode, &'static str> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [cmd, path, id] = args.as_slice()
        && cmd == "trace"
    {
        let db = Database::open(path).map_err(|_| "Database unavailable")?;
        let spans = db.spans(id).map_err(|_| "Cannot read trace")?;
        println!("{}", serde_json::Value::Array(spans));
        return Ok(ExitCode::SUCCESS);
    }
    if let [cmd, path, address] = args.as_slice()
        && matches!(cmd.as_str(), "serve" | "grpc" | "ws")
    {
        let db = Database::open(path).map_err(|_| "Database unavailable")?;
        use axioven_rpc::{Protocol, run_local};
        let app = common::bank(db)?;
        match cmd.as_str() {
            "grpc" => run_local(Protocol::Grpc, address, app),
            "ws" => run_local(Protocol::WebSocket, address, app),
            _ => axioven_http::run_local(address, app),
        }
        .map_err(|_| "Cannot serve ledger")?;
        return Ok(ExitCode::SUCCESS);
    }
    let [cmd, path] = args.as_slice() else {
        return Err(
            "Usage: ledger init|transfer DATABASE, ledger serve|grpc|ws DATABASE IP:PORT or ledger trace DATABASE TRACE_ID",
        );
    };
    if !matches!(cmd.as_str(), "init" | "transfer") {
        return Err("Expected init or transfer");
    }
    let db = Database::open(path).map_err(|_| "Database unavailable")?;
    let reply = if cmd == "init" {
        common::seed(&db)
    } else {
        let app = common::bank(db)?;
        let mut bytes = vec![];
        io::stdin()
            .take(BODY_LIMIT as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "Cannot read request")?;
        app.dispatch("/transfers", &bytes)
    };
    println!("{}", reply.json());
    Ok(if reply.completed() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
