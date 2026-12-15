//! Optional live observer. Snapshots contain no source text or aggregate payloads.
use super::{Env, Machine, Program, Result, Span, Stmt, Ty, Value, error};
use crate::Sources;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write,
};

#[derive(Default)]
pub struct DebugFrame {
    pub name: String,
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub locals: BTreeMap<String, String>,
}

/// Return false to end the current session without executing the pending site.
pub trait Debugger: Write + Send {
    fn visit(&mut self, frames: &[DebugFrame]) -> bool;
}

pub(super) struct Trace<'a> {
    pub sources: &'a Sources,
    pub observer: &'a mut dyn Debugger,
    pub frames: Vec<DebugFrame>,
}
fn summary(value: &Value) -> String {
    match value {
        Value::Bool(_) | Value::Int(_) | Value::Decimal(_) | Value::Unit => value.to_string(),
        Value::Secret(_) => "<protected>".into(),
        Value::Str(_) => "<String>".into(),
        Value::List(_) => "<List>".into(),
        Value::ConsoleWriter => "<ConsoleWriter>".into(),
        Value::Entity(n, _) => format!("<{n}>"),
        Value::Tag(n, _) | Value::Variant(n) => n.clone(),
        Value::Outcome(Ok(_)) => "Accepted".into(),
        Value::Outcome(Err(_)) => "Rejected".into(),
    }
}
pub(super) fn statement(stmt: &Stmt<Ty>) -> Span {
    match stmt {
        Stmt::For(l) => l.span,
        Stmt::Let(n, _) => n.span,
        Stmt::Return(span, _) => *span,
        Stmt::If(c, ..) | Stmt::Eval(c) => c.span,
    }
}
impl Machine<'_> {
    pub(super) fn visit(&mut self, span: Span, env: &Env) -> Result<()> {
        let Some(trace) = &mut self.debug else {
            return Ok(());
        };
        let Some(frame) = trace.frames.last_mut() else {
            return Ok(());
        };
        let Some((file, line, column)) = trace.sources.coordinates(span) else {
            return Ok(());
        };
        frame.file = file.into();
        frame.line = line;
        let input = trace.sources.text(span.file);
        frame.column = input
            .get(..span.start)
            .and_then(|s| s.rsplit('\n').next())
            .map_or(column, |line| line.encode_utf16().count() + 1);
        frame.locals = env
            .iter()
            .map(|(name, v)| (name.clone(), summary(v)))
            .collect();
        if !trace.observer.visit(&trace.frames) {
            return Err(error(
                "R4401",
                "runtime",
                span,
                "Debug session disconnected",
            ));
        }
        Ok(())
    }
}
fn visit_block(body: &[Stmt<Ty>], record: &mut impl FnMut(Span)) {
    for statement_node in body {
        record(statement(statement_node));
        match statement_node {
            Stmt::For(l) => {
                for condition in &l.invariants {
                    record(condition.span);
                }
                visit_block(&l.body, record)
            }
            Stmt::If(_, a, b) => {
                visit_block(a, record);
                visit_block(b, record);
            }
            _ => (),
        }
    }
}

impl Program {
    /// Lines where the live observer can stop, keyed by project-relative path.
    pub fn debug_lines(&self, sources: &Sources) -> BTreeMap<String, BTreeSet<usize>> {
        let mut lines = BTreeMap::<String, BTreeSet<usize>>::new();
        let mut record = |s| {
            if let Some((file, line, _)) = sources.coordinates(s) {
                lines.entry(file.into()).or_default().insert(line);
            }
        };
        for f in self.0.functions.values() {
            for (_, pred) in &f.contracts {
                record(pred.span);
            }
            for (_, pred) in &f.branches.rejects {
                record(pred.span);
            }
            for pred in &f.branches.failure {
                record(pred.span);
            }
            visit_block(&f.body, &mut record);
        }
        lines
    }
    /// Run a checked application with synchronous source-level stops.
    pub fn debug(&self, sources: &Sources, observer: &mut dyn Debugger) -> Result<()> {
        self.execute(
            &mut std::io::sink(),
            Some(Trace {
                sources,
                observer,
                frames: vec![],
            }),
        )
    }
}
