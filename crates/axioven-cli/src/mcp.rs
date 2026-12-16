//! Single-project MCP over stdio. Only legacy lifecycle state survives a request.
mod tools;
mod wire;

use crate::agent::Response;
use serde_json::{Value, json};
use std::io::{self, BufRead, Read, Write};

const MAX_INPUT: usize = 1024 * 1024;
const MAX_OUTPUT: usize = 16 * 1024 * 1024;
const CURRENT: &str = "2026-07-28";
const LEGACY: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const CAPS: &str = "io.modelcontextprotocol/clientCapabilities";
const CLIENT: &str = "io.modelcontextprotocol/clientInfo";

fn versions() -> Vec<&'static str> {
    std::iter::once(CURRENT).chain(LEGACY).collect()
}
fn info() -> Value {
    json!({"name":"axioven","version":env!("CARGO_PKG_VERSION")})
}
fn error(code: i32, message: &str) -> Value {
    json!({"code":code,"message":message})
}
fn invalid() -> Value {
    error(-32602, "Invalid parameters or unknown tool")
}
fn only(object: &Value, keys: &[&str]) -> bool {
    object
        .as_object()
        .is_some_and(|fields| fields.keys().all(|k| keys.contains(&k.as_str())))
}
fn client(info: &Value) -> bool {
    info["name"].is_string() && info["version"].is_string()
}
#[derive(Default, PartialEq)]
enum Legacy {
    #[default]
    New,
    Initializing,
    Ready,
}
impl Legacy {
    fn initialize(&mut self, params: &Value) -> Response {
        let version = params["protocolVersion"].as_str().ok_or_else(invalid)?;
        if *self != Self::New
            || !params["capabilities"].is_object()
            || !client(&params["clientInfo"])
        {
            return Err(invalid());
        }
        let negotiated = if LEGACY.contains(&version) {
            version
        } else {
            LEGACY[0]
        };
        *self = Self::Initializing;
        Ok(json!({"serverInfo":info(),"protocolVersion":negotiated,"capabilities":{"tools":{}}}))
    }
    fn request(&mut self, method: &str, params: &Value) -> Response {
        if !params.is_object() || params.get("_meta").is_some_and(|m| !m.is_object()) {
            return Err(invalid());
        }
        let meta = &params["_meta"];
        let modern =
            meta.get(VERSION).is_some() || meta.get(CAPS).is_some() || meta.get(CLIENT).is_some();
        if modern {
            let version = meta[VERSION].as_str().ok_or_else(invalid)?;
            if version != CURRENT {
                let mut e = error(-32022, "Unsupported protocol version");
                e["data"] = json!({"supported":versions(),"requested":version});
                return Err(e);
            }
            if !meta[CAPS].is_object() || meta.get(CLIENT).is_some_and(|v| !client(v)) {
                return Err(invalid());
            }
        } else if method == "initialize" {
            return self.initialize(params);
        } else if method != "ping" && *self != Self::Ready {
            return Err(invalid());
        }
        let mut result = match method {
            "server/discover" if modern && only(params, &["_meta"]) => {
                json!({"capabilities":{"tools":{}},"supportedVersions":versions()})
            }
            "ping" if only(params, &["_meta"]) => json!({}),
            "tools/list" if only(params, &["_meta"]) => tools::list(),
            "tools/call" => tools::call(params)?,
            "server/discover" | "tools/list" | "ping" => return Err(invalid()),
            _ => return Err(error(-32601, "Method not found")),
        };
        if modern {
            result["resultType"] = json!("complete");
            result["_meta"] = json!({"io.modelcontextprotocol/serverInfo":info()});
        }
        Ok(result)
    }
    fn handle(&mut self, bytes: &[u8]) -> Option<Value> {
        let malformed = || failure(Value::Null, error(-32600, "Invalid request"));
        let msg = match serde_json::from_slice::<wire::Message>(bytes) {
            Ok(m) => m.0,
            Err(e) if e.is_data() => return Some(malformed()),
            Err(_) => return Some(failure(Value::Null, error(-32700, "Parse error"))),
        };
        if msg["jsonrpc"] != "2.0" || !only(&msg, &["jsonrpc", "id", "method", "params"]) {
            return Some(malformed());
        }
        let Some(method) = msg["method"].as_str() else {
            return Some(malformed());
        };
        let empty = json!({});
        let params = msg.get("params").unwrap_or(&empty);
        let Some(id) = msg.get("id") else {
            if method == "notifications/initialized"
                && *self == Self::Initializing
                && only(params, &["_meta"])
                && params.get("_meta").is_none_or(Value::is_object)
            {
                *self = Self::Ready;
            }
            return None;
        };
        if !id.is_string() && !id.is_i64() && !id.is_u64() {
            return Some(malformed());
        }
        Some(match self.request(method, params) {
            Ok(result) => json!({"jsonrpc":"2.0","id":id,"result":result}),
            Err(e) => failure(id.clone(), e),
        })
    }
}
fn failure(id: Value, e: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":e})
}

fn session(mut input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut state = Legacy::default();
    let mut frame = vec![];
    loop {
        frame.clear();
        let size = input
            .by_ref()
            .take(MAX_INPUT as u64 + 1)
            .read_until(b'\n', &mut frame)?;
        if size == 0 {
            return Ok(());
        }
        if frame.last() == Some(&b'\n') {
            frame.pop();
        }
        let response = if frame.len() > MAX_INPUT {
            input.skip_until(b'\n')?;
            failure(Value::Null, error(-32600, "Request exceeds 1 MiB"))
        } else if let Some(reply) = state.handle(&frame) {
            reply
        } else {
            continue;
        };
        let bytes = serde_json::to_vec(&response)?;
        if bytes.len() > MAX_OUTPUT {
            let smaller = failure(
                response["id"].clone(),
                error(-32603, "Response exceeds 16 MiB. Select a symbol"),
            );
            serde_json::to_writer(&mut output, &smaller)?;
        } else {
            output.write_all(&bytes)?;
        }
        output.write_all(b"\n")?;
        output.flush()?;
    }
}
pub fn serve() -> io::Result<()> {
    session(io::stdin().lock(), io::stdout().lock())
}
