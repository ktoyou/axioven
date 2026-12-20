//! Explicit opt-in adapter. The prompt never becomes a shell command or argument.
use super::{LIMIT, Reply, invalid, parse, read_json};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Seek, Write},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

pub(super) fn schema(revision: &str) -> Value {
    json!({"type":"object","additionalProperties":false,
        "properties":{
            "sourceDigest":{"type":"string","enum":[revision]},
            "contract":{"type":"string"},
            "assumptions":{"type":"array","items":{"type":"string"}},
            "questions":{"type":"array","items":{"type":"string"}}
        },
        "required":["sourceDigest","contract","assumptions","questions"]})
}

pub(super) fn run(prompt: &Value) -> Result<Reply, Value> {
    let dir = tempfile::tempdir().map_err(invalid)?;
    let schema = dir.path().join("reply.schema.json");
    fs::write(&schema, prompt["responseSchema"].to_string()).map_err(invalid)?;
    let mut input = tempfile::tempfile().map_err(invalid)?;
    writeln!(input, "{prompt}").map_err(invalid)?;
    input.rewind().map_err(invalid)?;
    let mut command = Command::new("codex");
    command
        .current_dir(dir.path())
        .args([
            "exec",
            "--ephemeral",
            "--ignore-user-config",
            "--skip-git-repo-check",
            "--sandbox",
            "read-only",
            "--disable",
            "shell_tool",
            "-c",
            "web_search=\"disabled\"",
            "--color",
            "never",
            "--output-schema",
        ])
        .arg(schema)
        .arg("-")
        .stdin(input);
    let bytes = execute(&mut command, Duration::from_secs(180))?;
    parse(&bytes)
}

fn execute(command: &mut Command, timeout: Duration) -> Result<Vec<u8>, Value> {
    // Progress output may echo confidential inputs. Accept only the final reply.
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            invalid(format!(
                "Cannot start codex exec ({e}). Check PATH or use --prompt and --stdin"
            ))
        })?;
    let start = Instant::now();
    let pipe = child.stdout.take().expect("piped agent output");
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let _ = sender.send(read_json(pipe, LIMIT));
    });
    let expired = || invalid("Codex translation timed out");
    let result = (|| {
        loop {
            if let Some(status) = child.try_wait().map_err(invalid)? {
                if !status.success() {
                    return Err(invalid(format!(
                        "Codex failed ({status}). Check codex login status and codex exec --help, or use --prompt and --stdin"
                    )));
                }
                return receiver
                    .recv_timeout(timeout.saturating_sub(start.elapsed()))
                    .map_err(|_| expired())?;
            }
            if start.elapsed() >= timeout {
                return Err(expired());
            }
            thread::sleep(Duration::from_millis(25));
        }
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

#[cfg(all(test, unix))]
#[test]
fn translation_timeout_terminates_the_agent() {
    let mut command = Command::new("sleep");
    command.arg("10");
    let error = execute(&mut command, Duration::from_millis(20)).unwrap_err();
    assert!(error["message"].as_str().unwrap().contains("timed out"));
}
