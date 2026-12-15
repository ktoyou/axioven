use super::string;
use serde_json::Value;
use std::io::{self, Write};

fn code(text: &str) -> String {
    let count = text.chars().filter(|&c| c == '`').count() + 1;
    let marker = "`".repeat(count);
    let text = text.replace(['\n', '\r'], " ");
    if count == 1 {
        format!("{marker}{text}{marker}")
    } else {
        format!("{marker} {text} {marker}")
    }
}
pub fn markdown(report: &Value, out: &mut impl Write) -> io::Result<()> {
    writeln!(
        out,
        "# Axioven reference\n\nStatic checks passed. Rules and examples below are declarations. Run verify and test for evidence."
    )?;
    for entry in report["declarations"].as_array().into_iter().flatten() {
        let loc = &entry["location"];
        writeln!(
            out,
            "\n## {} {}\n",
            string(&entry["kind"]),
            code(string(&entry["name"]))
        )?;
        writeln!(
            out,
            "{} · {}\n",
            code(string(&entry["package"])),
            code(&format!(
                "{}:{}:{}",
                string(&loc["file"]),
                loc["line"],
                loc["column"]
            ))
        )?;
        writeln!(out, "{}", code(string(&entry["signature"])))?;
        if matches!(string(&entry["kind"]), "fn" | "spec") {
            let effects = entry["effects"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|e| code(string(e)))
                .collect::<Vec<_>>();
            if effects.is_empty() {
                writeln!(out, "\nPure operation.")?;
            } else {
                writeln!(out, "\nDeclared effects include {}.", effects.join(", "))?;
            }
        }
        let clauses = entry["clauses"].as_array().into_iter().flatten();
        for (i, c) in clauses.enumerate() {
            if i == 0 {
                writeln!(out)?;
            }
            let key = c["id"]
                .as_str()
                .map(|id| format!(" · {}", code(id)))
                .unwrap_or_default();
            let reason = c["reason"]
                .as_str()
                .map(|r| format!(" → {}", code(r)))
                .unwrap_or_default();
            writeln!(
                out,
                "- **{}** {}{reason}{key}",
                string(&c["kind"]),
                code(string(&c["text"]))
            )?;
        }
        let cases = entry["examples"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|item| code(string(&item["name"])))
            .collect::<Vec<_>>();
        if !cases.is_empty() {
            writeln!(out, "\nDeclared examples include {}.", cases.join(", "))?;
        }
    }
    Ok(())
}
