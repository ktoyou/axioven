//! TOOL-MD-014. These documents are author input, never executable sources or proof.
use crate::{USAGE, agent, issue, project};
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

pub(crate) const MAX_BYTES: usize = 1024 * 1024;
struct Role {
    key: &'static str,
    headings: [&'static str; 2],
    questions: [&'static str; 2],
}
const ROLES: [Role; 4] = [
    Role {
        key: "purpose",
        headings: ["Purpose", "Назначение"],
        questions: ["Who needs this and why?", "Кому и зачем это нужно?"],
    },
    Role {
        key: "behavior",
        headings: ["Behavior", "Поведение"],
        questions: [
            "What should people see on success and on refusal?",
            "Что должно происходить при успехе и при отказе?",
        ],
    },
    Role {
        key: "logic",
        headings: ["Logic", "Логика"],
        questions: [
            "Which rules, limits and exceptions determine the outcome?",
            "Какие правила, ограничения и исключения определяют результат?",
        ],
    },
    Role {
        key: "acceptance",
        headings: ["Acceptance criteria", "Критерии приёмки"],
        questions: [
            "Give concrete starting conditions, an action and the expected outcome.",
            "Приведите исходные условия, действие и ожидаемый результат.",
        ],
    },
];

pub fn handles(action: &str) -> bool {
    matches!(action, "init" | "check")
}

fn require_project() -> Result<(), Value> {
    if !fs::symlink_metadata("axioven.toml").is_ok_and(|m| m.is_file()) {
        return Err(issue(
            "Expected a regular axioven.toml in working directory",
        ));
    }
    Ok(())
}

pub(crate) fn validate_name(name: &str) -> Result<(), Value> {
    if name.split('/').any(|part| {
        !part.chars().any(char::is_alphanumeric)
            || !part
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-'))
    }) || name.starts_with('-')
    {
        return Err(issue(
            "Use a relative specification name without an extension",
        ));
    }
    Ok(())
}

fn create(name: &str, language: &str) -> Result<Value, Value> {
    let lang = match language {
        "en" => 0,
        "ru" => 1,
        _ => return Err(issue("Expected --lang en or --lang ru")),
    };
    validate_name(name)?;
    require_project()?;
    let (parent, title) = name.rsplit_once('/').unwrap_or(("", name));
    let mut path = PathBuf::new();
    for dir in std::iter::once("specs").chain(parent.split('/').filter(|s| !s.is_empty())) {
        path.push(dir);
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_dir() => (),
            Ok(_) => return Err(issue(format!("Expected directory at {}", path.display()))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                fs::create_dir(&path).map_err(issue)?
            }
            Err(e) => return Err(issue(e)),
        }
    }
    path.push(format!("{title}.spec.md"));
    let mut draft = format!("# {title}\n");
    for role in ROLES {
        draft.push_str(&format!(
            "\n## {}\n\n<!-- {} -->\n",
            role.headings[lang], role.questions[lang]
        ));
    }
    fs::File::create_new(&path)
        .and_then(|mut file| file.write_all(draft.as_bytes()))
        .map_err(|e| issue(format!("{}: {e}", path.display())))?;
    Ok(json!({"schemaVersion":1,"status":"Created","file":path,"language":language}))
}

fn line(text: &str, offset: usize) -> usize {
    text[..offset].bytes().filter(|&b| b == b'\n').count() + 1
}

pub(crate) fn validate(file: &str, text: &str) -> Result<Value, Value> {
    let error = |offset: usize, role: &str, message: String| {
        let start = text[..offset].rfind('\n').map_or(0, |p| p + 1);
        let end = offset + text[offset..].lines().next().unwrap_or("").len();
        let mut diagnostic = issue(message);
        diagnostic["code"] = json!("E6501");
        diagnostic["phase"] = json!("markdown");
        diagnostic["location"] = json!({"file":file,"start":offset,"end":end,
            "line":line(text,offset),"column":1+text[start..offset].chars().count()});
        diagnostic["details"] = json!({"section":role});
        diagnostic
    };
    let mut title = false;
    let mut sections = json!({});
    // A heading is pending only until the first visible body text. Heading text
    // and fenced examples never fill a section, even when they mention its role.
    let mut pending = None;
    let empty = |(offset, role): (usize, &Role)| {
        let [en, ru] = role.headings;
        error(
            offset,
            role.key,
            format!("Add content under ## {en} / {ru}"),
        )
    };
    let mut depth = 0usize;
    let mut events = Parser::new_ext(text, Options::ENABLE_TASKLISTS).into_offset_iter();
    while let Some((event, span)) = events.next() {
        match event {
            Event::Start(Tag::CodeBlock(_)) => {
                events.find(|(event, _)| matches!(event, Event::End(TagEnd::CodeBlock)));
            }
            Event::Start(Tag::Heading { level, .. }) => {
                let mut label = String::new();
                for (part, _) in events.by_ref() {
                    match part {
                        Event::End(TagEnd::Heading(_)) => break,
                        Event::Text(s) | Event::Code(s) => label.push_str(&s),
                        _ => (),
                    }
                }
                if depth != 0 {
                    continue;
                }
                if level == HeadingLevel::H1 {
                    if title || !label.chars().any(char::is_alphanumeric) {
                        return Err(error(
                            span.start,
                            "title",
                            "Expected one nonempty # title".into(),
                        ));
                    }
                    title = true;
                    continue;
                }
                if !title {
                    return Err(error(
                        span.start,
                        "title",
                        "Add a # title before the sections".into(),
                    ));
                }
                if level != HeadingLevel::H2 {
                    continue;
                }
                if let Some(section) = pending.take() {
                    return Err(empty(section));
                }
                let normalized = label.trim().to_lowercase().replace('ё', "е");
                let active = ROLES.iter().find(|r| {
                    r.headings
                        .iter()
                        .any(|h| h.to_lowercase().replace('ё', "е") == normalized)
                });
                if let Some(role) = active {
                    let [en, ru] = role.headings;
                    if sections.get(role.key).is_some() {
                        return Err(error(
                            span.start,
                            role.key,
                            format!("Duplicate section: {en} / {ru}"),
                        ));
                    }
                    sections[role.key] = json!(line(text, span.start));
                    pending = Some((span.start, role));
                }
            }
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            Event::Text(s) | Event::Code(s)
                if pending.is_some() && s.chars().any(char::is_alphanumeric) =>
            {
                pending = None
            }
            _ => (),
        }
    }
    if !title {
        return Err(error(0, "title", "Expected one nonempty # title".into()));
    }
    if let Some(section) = pending {
        return Err(empty(section));
    }
    for role in ROLES {
        if sections.get(role.key).is_none() {
            let [en, ru] = role.headings;
            return Err(error(
                text.len(),
                role.key,
                format!("Missing section: ## {en} / {ru}"),
            ));
        }
    }
    Ok(sections)
}

pub fn check() -> Result<Value, Value> {
    require_project()?;
    let mut paths = BTreeSet::new();
    let mut budget = project::Budget::default();
    project::discover(
        Path::new("."),
        "specs",
        |path| path.as_os_str().as_encoded_bytes().ends_with(b".spec.md"),
        &mut paths,
        &mut budget,
    )
    .map_err(issue)?;
    let mut documents = Vec::new();
    for path in paths {
        let name = path
            .to_str()
            .ok_or_else(|| issue("Specification path must be UTF-8"))?;
        let text =
            project::read_text(&path, MAX_BYTES).map_err(|e| issue(format!("{name}: {e}")))?;
        budget.source(text.len()).map_err(issue)?;
        let sections = validate(name, &text)?;
        let sibling = path.with_extension("axv");
        let companion = match fs::symlink_metadata(&sibling) {
            Ok(meta) if meta.is_file() => Some(sibling),
            Ok(_) => None,
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(issue(format!("{}: {e}", sibling.display()))),
        };
        documents.push(json!({"file":name,"sections":sections,"companion":companion}));
    }
    Ok(json!({"schemaVersion":1,"status":"StructureChecked","documents":documents}))
}

pub fn summary(report: &Value, out: &mut impl Write) -> io::Result<()> {
    let docs = report["documents"].as_array().expect("Markdown report");
    writeln!(out, "Markdown specifications checked: {}", docs.len())?;
    for doc in docs {
        write!(out, "  {}", crate::string(&doc["file"]))?;
        if let Some(path) = doc["companion"].as_str() {
            write!(out, " (companion: {path})")?;
        }
        writeln!(out)?;
    }
    Ok(())
}

pub fn command(args: &[String], json: bool, out: &mut impl Write) -> Result<bool, Value> {
    let report = match agent::arguments(args) {
        [cmd] if cmd == "check" => check()?,
        [cmd, name] if cmd == "init" => create(name, "en")?,
        [cmd, name, flag, lang] if cmd == "init" && flag == "--lang" => create(name, lang)?,
        _ => return Err(issue(USAGE)),
    };
    if json {
        writeln!(out, "{report}")
    } else if let Some(file) = report["file"].as_str() {
        writeln!(out, "Created {file}")
    } else {
        summary(&report, out)
    }
    .map_err(issue)?;
    Ok(true)
}
