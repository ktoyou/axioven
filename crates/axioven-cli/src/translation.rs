//! TOOL-TRANSLATE-015. Only a separate, revision-bound owner action writes a contract.
mod codex;
use crate::{agent, changes, issue, markdown, packages, project, publish};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const LIMIT: usize = 1024 * 1024;
const HELP: &str = "Use spec translate NAME (--prompt | --agent codex) [--include NAME]... | spec translate NAME --stdin | spec review NAME | spec approve NAME REVIEW_DIGEST";

fn invalid(message: impl ToString) -> Value {
    let mut e = issue(message);
    e["code"] = json!("E6502");
    e["phase"] = json!("translation");
    e
}

fn digest(value: &Value) -> String {
    let bytes = Sha256::digest(value.to_string().as_bytes());
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("sha256:{hex}")
}

struct Task {
    source: String,
    target: String,
    markdown: String,
    revision: String,
    docs: BTreeMap<PathBuf, String>,
    packages: packages::Graph,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Reply {
    source_digest: String,
    contract: String,
    assumptions: Vec<String>,
    questions: Vec<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Review {
    schema_version: u8,
    source: String,
    target: String,
    status: String,
    missing_implementations: Vec<String>,
    translation: Reply,
    review_digest: Option<String>,
}

fn read_json(mut reader: impl Read, limit: usize) -> Result<Vec<u8>, Value> {
    let mut bytes = Vec::new();
    reader
        .by_ref()
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(issue)?;
    if bytes.len() > limit {
        return Err(invalid(format!("Translation input exceeds {limit} bytes")));
    }
    Ok(bytes)
}

fn parse<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, Value> {
    // Struct deserialization also accepts positional arrays. Require named objects
    // and deserialize the original bytes to catch duplicate fields.
    let malformed = || invalid("Expected a JSON object matching the translation protocol");
    let shape: Value = serde_json::from_slice(bytes).map_err(|_| malformed())?;
    if !shape.is_object() || shape.get("translation").is_some_and(|t| !t.is_object()) {
        return Err(malformed());
    }
    serde_json::from_slice(bytes).map_err(|_| malformed())
}

impl Task {
    fn load(name: &str) -> Result<Self, Value> {
        markdown::validate_name(name)?;
        let source = format!("specs/{name}.spec.md");
        let target = format!("specs/{name}.spec.axv");
        // Project discovery rejects linked entries, including ancestor directories.
        let (sources, packages) = project::draft_snapshot().map_err(issue)?;
        let markdown = project::read_text(Path::new(&source), markdown::MAX_BYTES)
            .map_err(|e| issue(format!("{source}: {e}")))?;
        markdown::validate(&source, &markdown)?;
        let formal = changes::digest(&sources, &packages::describe(&packages));
        let revision = digest(&json!(["axioven.translation.v1", source, markdown, formal]));
        let docs = sources
            .documents()
            .map(|(path, text)| (PathBuf::from(path), text.to_owned()))
            .collect();
        Ok(Self {
            source,
            target,
            markdown,
            revision,
            docs,
            packages,
        })
    }

    fn existing(&self) -> Option<&String> {
        self.docs.get(Path::new(&self.target))
    }

    fn prompt(&self, args: &[String]) -> Result<Value, Value> {
        let mut context = BTreeMap::new();
        let mut size = self.existing().map_or(0, String::len);
        for pair in args.chunks(2) {
            let [flag, name] = pair else {
                return Err(issue(HELP));
            };
            if flag != "--include" {
                return Err(issue(HELP));
            }
            markdown::validate_name(name)?;
            let path = format!("specs/{name}.spec.axv");
            let text = self
                .docs
                .get(Path::new(&path))
                .ok_or_else(|| invalid(format!("Unknown context file {path}")))?;
            size += text.len();
            if path == self.target || context.insert(path, text).is_some() {
                return Err(invalid("Include each additional contract once"));
            }
        }
        if size > LIMIT {
            return Err(invalid("Combined formal context exceeds 1 MiB"));
        }
        Ok(json!({
            "schemaVersion":1,"instructions":include_str!("translation/instructions.txt"),
            "source":self.source,"target":self.target,"sourceDigest":self.revision,
            "markdown":self.markdown,"existingContract":self.existing(),"context":context,
            "responseSchema":codex::schema(&self.revision)
        }))
    }

    fn evaluate(&self, translation: Reply) -> Result<Review, Value> {
        if translation.source_digest != self.revision {
            return Err(invalid(
                "Source changed. Translate the current revision again",
            ));
        }
        if translation
            .questions
            .iter()
            .chain(&translation.assumptions)
            .any(|s| s.trim().is_empty())
        {
            return Err(invalid("Questions and assumptions must contain text"));
        }
        let mut report = Review {
            schema_version: 1,
            source: self.source.clone(),
            target: self.target.clone(),
            status: "NeedsClarification".into(),
            missing_implementations: vec![],
            translation,
            review_digest: None,
        };
        if !report.translation.questions.is_empty() {
            if !report.translation.contract.is_empty() {
                return Err(invalid(
                    "Leave the contract empty until the questions are resolved",
                ));
            }
            return Ok(report);
        }
        let mut docs = self.docs.clone();
        docs.insert(
            PathBuf::from(&self.target),
            report.translation.contract.clone(),
        );
        let candidate = changes::assemble(&self.packages, docs)?;
        report.missing_implementations =
            axiovenc::check_draft(&candidate, &self.target).map_err(|e| {
                // A failed agent call must leave the author something to fix.
                // Only return the reply, never the surrounding project snapshot.
                let mut diagnostic = e.json(&candidate);
                diagnostic["rejectedTranslation"] = json!(report.translation);
                diagnostic
            })?;
        report.status = "PendingOwnerReview".into();
        report.review_digest = Some(digest(&json!(["axioven.review.v1", report])));
        Ok(report)
    }

    fn recheck(name: &str) -> Result<(Self, Review), Value> {
        let input: Review = parse(&read_json(io::stdin(), 2 * LIMIT)?)?;
        // A pipe can stay open while the project changes. Snapshot after EOF.
        let task = Self::load(name)?;
        let original = json!(input);
        let checked = task.evaluate(input.translation)?;
        if original != json!(checked) {
            return Err(invalid("Review changed. Generate a fresh proposal"));
        }
        Ok((task, checked))
    }

    fn apply(&self, report: &Review, expected: &str) -> Result<Value, Value> {
        if report.review_digest.as_deref() != Some(expected) {
            return Err(invalid(
                "Supply the exact digest from a pending owner review",
            ));
        }
        let contract = &report.translation.contract;
        if let Some(old) = self.existing() {
            publish::publish(&[(&self.target, old, contract)]).map_err(issue)?;
        } else {
            // Publish a complete new file without clobbering a concurrent creation.
            let path = Path::new(&self.target);
            let mut stage =
                tempfile::NamedTempFile::new_in(path.parent().expect("specs directory"))
                    .map_err(issue)?;
            stage.write_all(contract.as_bytes()).map_err(issue)?;
            stage.as_file().sync_all().map_err(issue)?;
            stage.persist_noclobber(path).map_err(issue)?;
        }
        Ok(json!({"schemaVersion":1,"status":"Applied","file":self.target,"reviewDigest":expected}))
    }
}

fn display(out: &mut impl Write, task: &Task, report: &Review) -> io::Result<()> {
    let section = |out: &mut dyn Write, title: &str, text: &str| -> io::Result<()> {
        writeln!(out, "{title}")?;
        for line in text.lines() {
            let mut safe = String::new();
            for ch in line.chars() {
                if ch.is_control() || matches!(ch,'\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
                {
                    safe.extend(ch.escape_default());
                } else {
                    safe.push(ch);
                }
            }
            writeln!(out, "  | {safe}")?;
        }
        Ok(())
    };
    section(out, &task.source, &task.markdown)?;
    if let Some(old) = task.existing() {
        section(out, "Current contract", old)?;
    }
    if report.review_digest.is_some() {
        section(
            out,
            &format!("Proposed {}", task.target),
            &report.translation.contract,
        )?;
    }
    for assumption in &report.translation.assumptions {
        section(out, "Assumption", assumption)?
    }
    for question in &report.translation.questions {
        section(out, "Open question", question)?
    }
    writeln!(out, "{}", report.status)?;
    if let Some(digest) = &report.review_digest {
        writeln!(
            out,
            "Missing implementations: {:?}",
            report.missing_implementations
        )?;
        writeln!(
            out,
            "No tests or proofs run. Check the meaning against the Markdown."
        )?;
        writeln!(out, "Review digest: {digest}")?;
    }
    Ok(())
}

pub fn command(args: &[String], out: &mut impl Write) -> Result<bool, Value> {
    let [action, name, rest @ ..] = agent::arguments(args) else {
        return Err(issue(HELP));
    };
    markdown::validate_name(name)?;
    let result = match (action.as_str(), rest) {
        ("translate", [mode, extra @ ..]) if mode == "--prompt" => {
            Task::load(name)?.prompt(extra)?
        }
        ("translate", [mode]) if mode == "--stdin" => {
            let reply = parse(&read_json(io::stdin(), LIMIT)?)?;
            json!(Task::load(name)?.evaluate(reply)?)
        }
        ("translate", [mode, provider, extra @ ..]) if mode == "--agent" && provider == "codex" => {
            let prompt = Task::load(name)?.prompt(extra)?;
            let reply = codex::run(&prompt)?;
            // An agent call can take minutes. Re-read before issuing a review.
            json!(Task::load(name)?.evaluate(reply)?)
        }
        ("review", []) => {
            let (task, report) = Task::recheck(name)?;
            if args.len() == 2 {
                display(out, &task, &report).map_err(issue)?;
                return Ok(true);
            }
            json!(report)
        }
        ("approve", [expected]) => {
            let (task, report) = Task::recheck(name)?;
            task.apply(&report, expected)?
        }
        _ => return Err(issue(HELP)),
    };
    writeln!(out, "{result}").map_err(issue)?;
    Ok(true)
}
