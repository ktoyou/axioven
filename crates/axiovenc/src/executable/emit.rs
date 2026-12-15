//! Emit direct control flow for a closed graph. No input identifiers become code.
use super::{Action, Block, Executable, Routine, Site};
use crate::Sources;
use std::{collections::BTreeSet, fmt::Write};

impl Executable {
    /// Generate a standalone command for the rustc backend.
    /// Use the same source collection that was passed to check.
    pub fn command_source(&self, sources: &Sources) -> String {
        let mut code = String::from("#![forbid(unsafe_code)]\n");
        let conditions = self.routines(&mut code);
        let names = self
            .functions
            .iter()
            .map(|f| f.name.as_str())
            .collect::<Vec<_>>();
        writeln!(code, "static NAMES: &[&str] = &{names:?};").unwrap();
        code.push_str("static SITES: &[(&str, &str)] = &[\n");
        for (i, &span) in self.sites.iter().enumerate() {
            let location = sources
                .coordinates(span)
                .map_or_else(String::new, |(file, line, column)| {
                    format!("{file}:{line}:{column}: ")
                });
            let condition = if conditions.contains(&i) {
                sources.snippet(span).unwrap_or_default()
            } else {
                ""
            };
            writeln!(code, "({location:?}, {condition:?}),").unwrap();
        }
        let args = if self.writer { "&[1]" } else { "&[]" };
        writeln!(code, "];\nfn entry(out: &mut dyn std::io::Write) -> Outcome<i64> {{ f0(0, {}, {args}, out) }}", self.functions[0].site).unwrap();
        code.push_str(COMMAND);
        code
    }

    pub(super) fn routines(&self, code: &mut String) -> BTreeSet<Site> {
        code.push_str("mod operator {\n");
        code.push_str(include_str!("../operator.rs"));
        code.push_str("\n}\nmod scalar {\n");
        code.push_str(include_str!("scalar.rs"));
        code.push_str("\n}\nuse scalar::*;\nuse operator::Op;\n");
        writeln!(code, "static STRINGS: &[&str] = &{:?};", self.strings).unwrap();
        let mut conditions = BTreeSet::new();
        for (id, f) in self.functions.iter().enumerate() {
            writeln!(code, "#[inline(never)]\nfn f{id}(level: usize, caller: usize, args: &[i64], out: &mut dyn std::io::Write) -> Outcome<i64> {{").unwrap();
            writeln!(
                code,
                "let mut v = frame({}, caller)?; v[..{}].copy_from_slice(args);",
                f.slots.len(),
                f.result
            )
            .unwrap();
            code.push_str("'body: {\n");
            let mut emitter = Emitter {
                code,
                f,
                id,
                conditions: &mut conditions,
            };
            emitter.block(&f.body);
            emitter.code.push_str("}\n");
            emitter.block(&f.exit);
            writeln!(code, "Ok(v[{}])\n}}", f.result).unwrap();
        }
        conditions
    }
}

struct Emitter<'a> {
    code: &'a mut String,
    f: &'a Routine,
    id: usize,
    conditions: &'a mut BTreeSet<Site>,
}

impl Emitter<'_> {
    fn block(&mut self, block: &Block) {
        for step in block {
            let at = step.site;
            let kinds = &self.f.slots;
            let line = match &step.action {
                Action::Depth(d) => format!("depth(level + {d}, {at})?;"),
                Action::Set(dst, n) => format!("v[{dst}] = {n};"),
                Action::Copy(dst, x) => format!("v[{dst}] = v[{x}];"),
                Action::Unary(dst, op, x) => format!(
                    "v[{dst}] = unary(Op::{op:?}, v[{x}], Kind::{:?}, {at})?;",
                    kinds[*x]
                ),
                Action::Binary(dst, op, a, b) => format!(
                    "v[{dst}] = binary(Op::{op:?}, v[{a}], v[{b}], Kind::{:?}, {at})?;",
                    kinds[*a]
                ),
                Action::Call {
                    dst,
                    target,
                    args,
                    depth,
                } => {
                    let args = args
                        .iter()
                        .map(|a| format!("v[{a}]"))
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!("v[{dst}] = f{target}(level + {depth}, {at}, &[{args}], out)?;")
                }
                Action::Print { dst, value, writer } => {
                    let writer =
                        writer.map_or_else(|| "None".to_owned(), |w| format!("Some(v[{w}])"));
                    format!(
                        "print(out, {writer}, Kind::{:?}, v[{value}], STRINGS, {at})?; v[{dst}] = 0;",
                        kinds[*value]
                    )
                }
                Action::Branch(c, yes, no) => {
                    writeln!(self.code, "if v[{c}] == 1 {{").unwrap();
                    self.block(yes);
                    self.code.push_str("} else {\n");
                    self.block(no);
                    self.code.push_str("}\n");
                    continue;
                }
                Action::Leave(x) => format!("v[{}] = v[{x}]; break 'body;", self.f.result),
                Action::Contract { condition, post } => {
                    self.conditions.insert(at);
                    let related = if *post {
                        self.f.site.to_string()
                    } else {
                        "caller".into()
                    };
                    format!(
                        "contract(v[{condition}], {post}, {at}, {related}, {})?;",
                        self.id
                    )
                }
                Action::Validate { value, bound, rule } => {
                    self.conditions.insert(*rule);
                    format!("validate(v[{value}], Bound::{bound:?}, {rule}, {at}, STRINGS)?;")
                }
            };
            writeln!(self.code, "{line}").unwrap();
        }
    }
}

const COMMAND: &str = r#"
fn main() -> std::process::ExitCode {
    if let Err(f) = entry(&mut std::io::stdout().lock()) {
        let (location, condition) = SITES[f.site];
        let mut message = format!("{location}error[{}] (runtime): {}", f.code, f.message);
        if let Some(owner) = f.owner {
            message.push_str(&format!(" in {}", NAMES[owner]));
        }
        if let Some(site) = f.related {
            message.push_str(&format!("\n  {condition}\n  {}related declaration or call", SITES[site].0));
        }
        use std::io::Write;
        let _ = writeln!(std::io::stderr(), "{message}");
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}
"#;
