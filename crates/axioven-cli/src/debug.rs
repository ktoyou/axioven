//! Synchronous Debug Adapter Protocol for one checked interpreter launch.
use super::{human, project, rpc};
use axiovenc::{DebugFrame, Debugger, Program, Sources};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, BufReader, Write},
    path::{Path, PathBuf},
};

struct Adapter {
    input: BufReader<io::Stdin>,
    seq: u64,
    root: PathBuf,
    lines: BTreeMap<String, BTreeSet<usize>>,
    points: BTreeMap<String, BTreeSet<usize>>,
    line_base: usize,
    column_base: usize,
    entry: bool,
    stop_at_depth: Option<usize>,
    disconnected: bool,
    failure: Option<io::Error>,
}
impl Adapter {
    fn send(&mut self, mut message: Value) -> io::Result<()> {
        self.seq += 1;
        message["seq"] = json!(self.seq);
        rpc::send(&mut io::stdout().lock(), &message)
    }
    fn event(&mut self, name: &str, body: Value) -> io::Result<()> {
        self.send(json!({"type":"event","event":name,"body":body}))
    }
    fn response(&mut self, r: &Value, body: Value) -> io::Result<()> {
        self.send(json!({"type":"response","request_seq":r["seq"],"success":true,"command":r["command"],"body":body}))
    }
    fn reject(&mut self, r: &Value, reason: &str) -> io::Result<()> {
        self.send(json!({"type":"response","request_seq":r["seq"],"success":false,"command":r["command"],"message":reason}))
    }
    fn request(&mut self) -> io::Result<Option<Value>> {
        while let Some(bytes) = rpc::read(&mut self.input)? {
            let r: Value = serde_json::from_slice(&bytes)?;
            if r["type"] != "request" {
                continue;
            }
            if r["command"] == "disconnect" {
                self.response(&r, json!({}))?;
                break;
            }
            return Ok(Some(r));
        }
        self.disconnected = true;
        Ok(None)
    }
    fn breakpoints(&mut self, args: &Value) -> Value {
        let path = Path::new(args["source"]["path"].as_str().unwrap_or_default());
        let file = path
            .strip_prefix(&self.root)
            .ok()
            .and_then(Path::to_str)
            .unwrap_or_default();
        let executable = self.lines.get(file);
        let mut points = BTreeSet::new();
        let mut replies = vec![];
        for item in args["breakpoints"].as_array().into_iter().flatten() {
            let line = item["line"]
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .and_then(|n| n.checked_sub(self.line_base))
                .and_then(|n| n.checked_add(1));
            let verified = line.is_some_and(|n| executable.is_some_and(|set| set.contains(&n)))
                && ["condition", "hitCondition", "logMessage"]
                    .iter()
                    .all(|field| item.get(field).is_none());
            if let Some(n) = line.filter(|_| verified) {
                points.insert(n);
            }
            replies.push(json!({"verified":verified,"line":item["line"]}));
        }
        self.points.insert(file.into(), points);
        json!({"breakpoints":replies})
    }
    fn common(&mut self, request: &Value) -> io::Result<()> {
        match request["command"].as_str() {
            Some("threads") => self.response(request, json!({"threads":[{"id":1,"name":"main"}]})),
            Some("setBreakpoints") => {
                let body = self.breakpoints(&request["arguments"]);
                self.response(request, body)
            }
            Some("setExceptionBreakpoints") if request["arguments"]["filters"] == json!([]) => {
                self.response(request, json!({"breakpoints":[]}))
            }
            _ => self.reject(request, "Unsupported request in this state"),
        }
    }

    fn launch(&mut self) -> io::Result<Option<(Sources, Program)>> {
        let mut initialized = false;
        while let Some(request) = self.request()? {
            let args = &request["arguments"];
            match request["command"].as_str() {
                Some("initialize") if !initialized => {
                    if args["pathFormat"] == "uri" {
                        self.reject(&request, "Use native file paths")?;
                        return Ok(None);
                    }
                    self.line_base = usize::from(args["linesStartAt1"] != false);
                    self.column_base = usize::from(args["columnsStartAt1"] != false);
                    self.response(&request, json!({"supportsConfigurationDoneRequest":true}))?;
                    initialized = true;
                }
                Some("launch") if initialized => {
                    if let Some(dir) = args["project"].as_str().or_else(|| args["cwd"].as_str()) {
                        self.root = self.root.join(dir);
                    }
                    let sources = match project::snapshot(&self.root, &Default::default()) {
                        Ok(s) => s,
                        Err(e) => {
                            self.reject(&request, &e.to_string())?;
                            return Ok(None);
                        }
                    };
                    let program = match axiovenc::check(&sources) {
                        Ok(p) => p,
                        Err(e) => {
                            self.reject(&request, &human(&e.json(&sources)))?;
                            return Ok(None);
                        }
                    };
                    self.entry = args["stopOnEntry"] == true;
                    self.lines = program.debug_lines(&sources);
                    self.event("initialized", json!({}))?;
                    while let Some(next) = self.request()? {
                        if next["command"] == "configurationDone" {
                            self.response(&next, json!({}))?;
                            self.response(&request, json!({}))?;
                            return Ok(Some((sources, program)));
                        }
                        self.common(&next)?;
                    }
                    break;
                }
                _ => self.reject(&request, "Expected initialize followed by launch")?,
            }
        }
        Ok(None)
    }
    fn pause(&mut self, frames: &[DebugFrame]) -> io::Result<bool> {
        let Some(top) = frames.last() else {
            return Ok(true);
        };
        let reason = if self.entry {
            self.entry = false;
            "entry"
        } else if self
            .points
            .get(&top.file)
            .is_some_and(|lines| lines.contains(&top.line))
        {
            "breakpoint"
        } else if self
            .stop_at_depth
            .is_some_and(|depth| frames.len() <= depth)
        {
            "step"
        } else {
            return Ok(true);
        };
        self.event(
            "stopped",
            json!({"reason":reason,"threadId":1,"allThreadsStopped":true}),
        )?;
        while let Some(r) = self.request()? {
            let args = &r["arguments"];
            let command = r["command"].as_str().unwrap_or_default();
            match command {
                "stackTrace" => {
                    let start = args["startFrame"].as_u64().unwrap_or(0) as usize;
                    let count = args["levels"]
                        .as_u64()
                        .filter(|n| *n > 0)
                        .map_or(frames.len(), |n| n as usize);
                    let stack=frames.iter().rev().enumerate().skip(start).take(count).map(|(i,f)|json!({
                        "id":i+1,"name":f.name,"source":{"path":self.root.join(&f.file),"name":f.file},
                        "line":f.line.saturating_sub(1)+self.line_base,"column":f.column.saturating_sub(1)+self.column_base
                    })).collect::<Vec<_>>();
                    self.response(&r, json!({"stackFrames":stack,"totalFrames":frames.len()}))?;
                }
                "scopes" | "variables" => {
                    let field = if command == "scopes" {
                        "frameId"
                    } else {
                        "variablesReference"
                    };
                    let index = args[field].as_u64().unwrap_or(0) as usize;
                    let Some(frame) = frames.len().checked_sub(index).and_then(|i| frames.get(i))
                    else {
                        self.reject(&r, "Unknown frame or scope")?;
                        continue;
                    };
                    if command == "scopes" {
                        self.response(&r,json!({"scopes":[{"name":"Locals","variablesReference":index,"expensive":false}]}))?;
                    } else {
                        let vars=frame.locals.iter().map(|(name,value)|json!({"name":name,"value":value,"variablesReference":0})).collect::<Vec<_>>();
                        self.response(&r, json!({"variables":vars}))?;
                    }
                }
                "continue" | "stepIn" | "stepOut" | "next" => {
                    self.stop_at_depth = match command {
                        "stepIn" => Some(usize::MAX),
                        "next" => Some(frames.len()),
                        "stepOut" => Some(frames.len() - 1),
                        _ => None,
                    };
                    let body = if command == "continue" {
                        json!({"allThreadsContinued":true})
                    } else {
                        json!({})
                    };
                    self.response(&r, body)?;
                    return Ok(true);
                }
                _ => self.common(&r)?,
            }
        }
        Ok(false)
    }
}
impl Debugger for Adapter {
    fn visit(&mut self, frames: &[DebugFrame]) -> bool {
        match self.pause(frames) {
            Ok(go) => go,
            Err(e) => {
                self.failure = Some(e);
                false
            }
        }
    }
}
impl Write for Adapter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.event(
            "output",
            json!({"category":"stdout","output":String::from_utf8_lossy(bytes)}),
        )?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub fn serve() -> io::Result<()> {
    let mut adapter = Adapter {
        input: BufReader::new(io::stdin()),
        seq: 0,
        root: std::env::current_dir()?,
        lines: BTreeMap::new(),
        points: BTreeMap::new(),
        line_base: 1,
        column_base: 1,
        entry: false,
        stop_at_depth: None,
        disconnected: false,
        failure: None,
    };
    let Some((sources, program)) = adapter.launch()? else {
        return Ok(());
    };
    let result = program.debug(&sources, &mut adapter);
    if let Some(e) = adapter.failure {
        return Err(e);
    }
    if !adapter.disconnected {
        if let Err(e) = &result {
            adapter.event(
                "output",
                json!({"category":"stderr","output":format!("{}\n",human(&e.json(&sources)))}),
            )?;
        }
        adapter.event("exited", json!({"exitCode":i32::from(result.is_err())}))?;
    }
    adapter.event("terminated", json!({}))
}
