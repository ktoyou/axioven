//! LSP lifecycle and project diagnostics. All writes go through the protocol.
mod text;
use super::{
    project::{self, Document, Overlays},
    rpc,
};
use axiovenc::Sources;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::{Path, PathBuf},
};

fn reply(id: &Value, result: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"result":result})
}
fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}
fn notify(method: &str, params: Value) -> Value {
    json!({"jsonrpc":"2.0","method":method,"params":params})
}
fn log(reason: &str) -> Value {
    notify("window/logMessage", json!({"type":2,"message":reason}))
}

#[derive(Default)]
struct Workspace {
    open: Overlays,
    published: BTreeSet<PathBuf>,
}
impl Workspace {
    fn fits(&self, path: &Path, text: &str) -> bool {
        let mut budget = project::Budget::default();
        budget.source(text.len()).is_ok()
            && self
                .open
                .iter()
                .all(|(p, doc)| p == path || budget.source(doc.text.len()).is_ok())
    }

    fn uri(&self, path: &Path) -> String {
        self.open
            .get(path)
            .map_or_else(|| text::uri(path), |d| d.uri.clone())
    }
    fn location(
        &self,
        root: &Path,
        sources: &Sources,
        location: &Value,
    ) -> Option<(PathBuf, Value)> {
        let file = location["file"].as_str()?;
        let (_, input) = sources.documents().find(|(path, _)| *path == file)?;
        let start = text::position(input, location["start"].as_u64()? as usize)?;
        let end = text::position(input, location["end"].as_u64()? as usize)?;
        let path = root.join(file);
        let location = json!({"uri":self.uri(&path),"range":{"start":start,"end":end}});
        Some((path, location))
    }
    fn check(&mut self, root: &Path, related: bool) -> Vec<Value> {
        let mut messages = vec![];
        let mut diagnostics = BTreeMap::<PathBuf, Vec<Value>>::new();
        for path in self.published.iter().chain(self.open.keys()) {
            diagnostics.entry(path.clone()).or_default();
        }
        self.published.clear();
        match project::snapshot(root, &self.open) {
            Err(e) => messages.push(log(&e.to_string())),
            Ok(sources) => {
                if let Err(err) = axiovenc::check(&sources) {
                    let e = err.json(&sources);
                    if let Some((path, loc)) = self.location(root, &sources, &e["location"]) {
                        let mut d = json!({
                            "severity": 1, "code": e["code"], "source": "axioven",
                            "message": e["message"], "range": loc["range"],
                            "data": {"phase": e["phase"], "help": e["help"]}
                        });
                        if related {
                            let mut links = vec![];
                            for l in e["related"].as_array().into_iter().flatten() {
                                if let Some((_, location)) = self.location(root, &sources, l) {
                                    links.push(json!({"location": location, "message": "Related declaration or call"}));
                                }
                            }
                            if !links.is_empty() {
                                d["relatedInformation"] = json!(links);
                            }
                        }
                        self.published.insert(path.clone());
                        diagnostics.entry(path).or_default().push(d);
                    } else {
                        messages.push(log(&super::human(&e)));
                    }
                }
            }
        }
        for (path, items) in diagnostics {
            let mut params = json!({"uri":self.uri(&path),"diagnostics":items});
            if let Some(doc) = self.open.get(&path) {
                params["version"] = json!(doc.version);
            }
            messages.push(notify("textDocument/publishDiagnostics", params));
        }
        messages
    }
}

#[derive(Default)]
struct Server {
    roots: Vec<PathBuf>,
    projects: BTreeMap<PathBuf, Workspace>,
    related: bool,
    initialized: bool,
    shutdown: bool,
}

impl Server {
    fn document_request(&self, id: &Value, params: &Value, symbols: bool) -> Value {
        let Some(path) = params["textDocument"]["uri"].as_str().and_then(text::path) else {
            return error(id, -32602, "Expected a local document");
        };
        let Some((root, w, doc)) = self
            .projects
            .iter()
            .find_map(|(r, w)| w.open.get(&path).map(|d| (r, w, d)))
        else {
            return error(id, -32602, "Document is not open");
        };
        let Ok(sources) = project::snapshot(root, &w.open) else {
            return error(id, -32803, "Cannot load project");
        };
        let Some(selected) = path.strip_prefix(root).ok().and_then(Path::to_str) else {
            return error(id, -32602, "Unknown document");
        };
        if symbols {
            let Ok(program) = axiovenc::check(&sources) else {
                return reply(id, json!([]));
            };
            let reference = program.documentation(&sources);
            let mut rows = vec![];
            for entry in reference["declarations"].as_array().into_iter().flatten() {
                if entry["location"]["file"] != selected {
                    continue;
                }
                let Some((_, location)) = w.location(root, &sources, &entry["location"]) else {
                    continue;
                };
                let kind = match entry["kind"].as_str() {
                    Some("enum" | "lifecycle") => 10,
                    Some("entity") => 23,
                    Some("value") => 5,
                    _ => 12,
                };
                rows.push(
                    json!({"name":entry["name"],"detail":entry["signature"],"kind":kind,
                    "range":location["range"],"selectionRange":location["range"]}),
                );
            }
            return reply(id, json!(rows));
        }
        let Ok(candidate) = axiovenc::format_document(&sources, selected) else {
            return error(id, -32803, "Fix project errors before formatting");
        };
        if project::Budget::check(&candidate).is_err() {
            return error(id, -32803, "Formatted project exceeds source limits");
        }
        let Some((_, new)) = candidate.documents().find(|(p, _)| root.join(p) == path) else {
            return error(id, -32602, "Unknown document");
        };
        if new == doc.text {
            return reply(id, json!([]));
        }
        let end = text::position(&doc.text, doc.text.len());
        reply(
            id,
            json!([{"range":{"start":{"line":0,"character":0},"end":end},"newText":new}]),
        )
    }
    fn sync(&mut self, method: &str, params: &Value) -> Option<Vec<Value>> {
        let doc = &params["textDocument"];
        let uri = doc["uri"].as_str()?;
        let path = text::path(uri)?;
        let root = self
            .projects
            .iter()
            .find(|(_, w)| w.open.contains_key(&path))
            .map(|(r, _)| r.clone())
            .or_else(|| project::root_for(&path, &self.roots))?;
        let workspace = self.projects.entry(root.clone()).or_default();
        match method {
            "textDocument/didOpen" => {
                let text = doc["text"].as_str()?;
                if workspace.open.contains_key(&path) {
                    return None;
                }
                if !workspace.fits(&path, text) {
                    return Some(vec![log("Open documents exceed project limits")]);
                }
                workspace.open.insert(
                    path,
                    Document {
                        version: doc["version"].as_i64()?,
                        text: text.into(),
                        uri: uri.into(),
                    },
                );
            }
            "textDocument/didChange" => {
                let old = workspace.open.get(&path)?;
                let version = doc["version"].as_i64()?;
                if version <= old.version {
                    return None;
                }
                let text = text::edited(&old.text, &params["contentChanges"])?;
                if !workspace.fits(&path, &text) {
                    return Some(vec![log("Open documents exceed project limits")]);
                }
                let old = workspace.open.get_mut(&path)?;
                old.text = text;
                old.version = version;
            }
            "textDocument/didClose" => {
                if uri != workspace.open.get(&path)?.uri {
                    return Some(vec![log("Inconsistent document URI")]);
                }
                workspace.open.remove(&path)?;
                workspace.published.insert(path);
            }
            "textDocument/didSave" => {
                workspace.open.get(&path)?;
            }
            _ => return None,
        }
        Some(workspace.check(&root, self.related))
    }

    fn handle(&mut self, msg: &Value) -> Vec<Value> {
        let id = &msg["id"];
        let params = &msg["params"];
        let Some(method) = msg["method"].as_str() else {
            if msg.get("result").is_some() || msg.get("error").is_some() {
                return vec![];
            }
            return vec![error(id, -32600, "Invalid request")];
        };
        if msg["jsonrpc"] != "2.0" {
            return vec![error(id, -32600, "Expected JSON-RPC 2.0")];
        }
        let request = msg.get("id").is_some();
        if self.shutdown || (method == "initialize" && self.initialized) {
            return if request {
                vec![error(id, -32600, "Invalid lifecycle state")]
            } else {
                vec![]
            };
        }
        if method == "initialize" && request {
            self.roots = params["workspaceFolders"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|folder| text::path(folder["uri"].as_str()?))
                .collect();
            if self.roots.is_empty() {
                let root = match params["rootUri"].as_str() {
                    Some(uri) => text::path(uri),
                    None => std::env::current_dir().ok(),
                };
                let Some(root) = root else {
                    return vec![error(id, -32602, "Expected a local workspace URI")];
                };
                self.roots.push(root);
            }
            self.related = params["capabilities"]["textDocument"]["publishDiagnostics"]["relatedInformation"]
                == true;
            self.initialized = true;
            return vec![reply(
                id,
                json!({"capabilities":{"positionEncoding":"utf-16",
                "documentFormattingProvider":true,"documentSymbolProvider":true,"textDocumentSync":{"openClose":true,"change":2,"save":true}},
                "serverInfo":{"name":"axioven","version":env!("CARGO_PKG_VERSION")}}),
            )];
        }
        if !self.initialized {
            return if request {
                vec![error(id, -32002, "Server not initialized")]
            } else {
                vec![]
            };
        }
        match method {
            "textDocument/formatting" | "textDocument/documentSymbol" if request => {
                vec![self.document_request(id, params, method == "textDocument/documentSymbol")]
            }
            "shutdown" if request => {
                self.shutdown = true;
                vec![reply(id, Value::Null)]
            }
            _ if request => vec![error(id, -32601, "Method not found")],
            "workspace/didChangeWatchedFiles" => self
                .projects
                .iter_mut()
                .flat_map(|(root, w)| w.check(root, self.related))
                .collect(),
            "textDocument/didOpen"
            | "textDocument/didChange"
            | "textDocument/didSave"
            | "textDocument/didClose" => self
                .sync(method, params)
                .unwrap_or_else(|| vec![log("Ignored invalid or stale document update")]),
            _ => vec![],
        }
    }
}

pub(super) fn serve() -> io::Result<bool> {
    let (mut input, mut out) = (io::stdin().lock(), io::stdout().lock());
    let mut server = Server::default();
    while let Some(bytes) = rpc::read(&mut input)? {
        let msg = match serde_json::from_slice::<Value>(&bytes) {
            Ok(msg) => msg,
            Err(_) => {
                rpc::send(&mut out, &error(&Value::Null, -32700, "Invalid JSON"))?;
                continue;
            }
        };
        if msg["method"] == "exit" && msg["jsonrpc"] == "2.0" {
            return Ok(server.shutdown);
        }
        for message in server.handle(&msg) {
            rpc::send(&mut out, &message)?;
        }
    }
    Ok(server.shutdown)
}
